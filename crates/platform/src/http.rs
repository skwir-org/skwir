//! The HTTP client of the plugins that make requests (ADR-020: map
//! tiles; ADR-142: whether a new version is out; ADR-093 as amended: a
//! model pack the user fetches, `Http::download`), moved here from
//! `map-tiles` once a second plugin needed it (the `http` feature): HTTP/2
//! where the server speaks it, negotiated in TLS, so every tile of a view
//! travels at once on one connection; HTTP/1.1 otherwise, on a few
//! kept-alive connections. hyper and rustls as gpui already links them,
//! with the system's certificates (`rustls-platform-verifier`), run by the
//! caller's own tokio runtime. A utility, not a contract: the core has no
//! network layer, and only a plugin declaring `network` uses it.
//!
//! Requests go through the proxy the user set (`proxy`): the variables
//! curl reads, else the system's settings.
//!
//! The TLS configuration is a parameter: the application passes the
//! system's, and only a test passes another, with the one certificate
//! authority it trusts. Nothing at runtime can be told to trust more.
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context as _;
use bytes::Bytes;
use http_body_util::{BodyExt, Empty, Limited};
use hyper::header::{HeaderName, HeaderValue, USER_AGENT};
use hyper_util::client::legacy::Client;
use hyper_util::rt::TokioExecutor;
use skwir_core::words;

/// A request takes at most this long, from its call to the last byte (the
/// wait for another request's connection to the server and a second try
/// included), unless the client says otherwise (`Http::limited`). The
/// requests of a burst to a server not yet connected to share it with the
/// first one's connection: on a slow link, a view's other map tiles have
/// what the first tile left them, and a server that never answers fails
/// them all at once, not one after another.
const DEADLINE: Duration = Duration::from_secs(15);
/// An answer larger than this is refused, unless the client says
/// otherwise: a tile larger is not a tile.
const MAX_BODY: usize = 4 * 1024 * 1024;
/// How long an idle connection is kept.
const IDLE: Duration = Duration::from_secs(60);
/// A server answered within this: its connection is surely still open.
const WARM: Duration = Duration::from_secs(50);
/// A download whose server sends nothing for this long is given up: its
/// length has no deadline, as a large file on a slow link takes long.
const STALL: Duration = Duration::from_secs(30);
/// How often a download waiting for the server looks whether it was
/// cancelled.
const LOOK: Duration = Duration::from_millis(250);
/// Redirects a download follows at most.
const REDIRECTS: usize = 5;

/// What a server answered.
pub struct Answer {
    pub status: u16,
    pub headers: hyper::HeaderMap,
    pub body: Vec<u8>,
    /// The protocol the answer came in (`HTTP/2.0`, `HTTP/1.1`).
    pub version: hyper::Version,
}

mod proxy;

pub struct Http {
    client: Client<hyper_rustls::HttpsConnector<proxy::Proxied>, Empty<Bytes>>,
    user_agent: HeaderValue,
    /// The longest a request takes, and the largest answer read.
    deadline: Duration,
    max_body: usize,
    /// By server (scheme, host, port): when it last answered. Whether it
    /// speaks HTTP/2 is only learnt once a connection is open, so a burst
    /// of requests to a server not connected to would open a connection
    /// each; the first goes alone and the others wait for its connection,
    /// then share it (HTTP/2) or open their own (HTTP/1.1).
    servers: std::sync::Mutex<
        std::collections::HashMap<String, Arc<tokio::sync::Mutex<Option<std::time::Instant>>>>,
    >,
}

/// The TLS provider the client (and its tests' server) use: *ring*.
/// rustls 0.23.48 deprecates it, as it has no post-quantum key exchange;
/// aws-lc-rs, which has, would bring a C build and its licences, a
/// choice of its own.
#[allow(
    deprecated,
    reason = "ring stays until aws-lc-rs is chosen; see the comment above"
)]
fn tls_provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

impl Http {
    /// A client that trusts what the system trusts, through the proxy the
    /// user set.
    pub fn system(user_agent: &str) -> anyhow::Result<Http> {
        use rustls_platform_verifier::BuilderVerifierExt as _;
        let tls = rustls::ClientConfig::builder_with_provider(tls_provider())
            .with_safe_default_protocol_versions()?
            .with_platform_verifier()?
            .with_no_client_auth();
        Http::with(tls, user_agent, proxy::Settings::read())
    }

    /// A client over `tls`, through the proxies `settings` name: the
    /// system's outside tests.
    fn with(
        tls: rustls::ClientConfig,
        user_agent: &str,
        settings: proxy::Settings,
    ) -> anyhow::Result<Http> {
        let connector = hyper_rustls::HttpsConnectorBuilder::new()
            .with_tls_config(tls)
            .https_or_http()
            .enable_http1()
            .enable_http2()
            .wrap_connector(proxy::Proxied::new(settings));
        let client = Client::builder(TokioExecutor::new())
            .pool_idle_timeout(IDLE)
            .build(connector);
        Ok(Http {
            client,
            user_agent: HeaderValue::from_str(user_agent)?,
            deadline: DEADLINE,
            max_body: MAX_BODY,
            servers: std::sync::Mutex::default(),
        })
    }

    /// The same client, a request taking at most `deadline` and an answer
    /// read up to `max_body` bytes: a check for a new version waits less
    /// and reads less than a tile does.
    #[must_use]
    pub fn limited(mut self, deadline: Duration, max_body: usize) -> Http {
        self.deadline = deadline;
        self.max_body = max_body;
        self
    }

    /// GET `url` with `headers`, which replace skwir's User-Agent when
    /// they name one, within the client's deadline. A connection that
    /// fails is tried once more: a server closes idle ones, and the first
    /// request on one it closed fails. The first request to a server not
    /// connected to goes alone (`servers`). Why it got no answer is said
    /// in Skwir's words; what the network library said is logged.
    ///
    /// The deadline is a timer of the caller's runtime, which cannot fire
    /// while the system's certificate check runs: on Windows and macOS
    /// that check may ask the network itself whether a certificate was
    /// revoked (Windows waits up to 10 s for it), and a request then takes
    /// that much longer. On Linux the check reads only this machine.
    pub async fn get(&self, url: &str, headers: &[(String, String)]) -> anyhow::Result<Answer> {
        tokio::time::timeout(self.deadline, self.get_gated(url, headers))
            .await
            .map_err(|_| {
                anyhow::anyhow!(words!(
                    http_timed_out = "the server did not answer in time",
                    note = "Why a request failed: the server it was sent to was waited for long enough."
                ))
            })?
    }

    async fn get_gated(&self, url: &str, headers: &[(String, String)]) -> anyhow::Result<Answer> {
        let uri: hyper::Uri = url.parse().context(words!(
            http_not_address = "not an address",
            note = "Why a request was not made: what it was to be sent to is no web address."
        ))?;
        let server = format!(
            "{}://{}",
            uri.scheme_str().unwrap_or(""),
            uri.authority().map_or("", |a| a.as_str())
        );
        let gate = Arc::clone(
            self.servers
                .lock()
                .map_err(|_| {
                    anyhow::anyhow!(words!(
                        http_stopped = "the requests stopped",
                        note = "Why a request was not made: what makes them broke down."
                    ))
                })?
                .entry(server)
                .or_default(),
        );
        let mut last = gate.lock().await;
        if last.is_none_or(|at| at.elapsed() > WARM) {
            // Alone: the others wait here for this connection.
            let answer = self.get_retrying(url, headers).await;
            if answer.is_ok() {
                *last = Some(std::time::Instant::now());
            }
            return answer;
        }
        drop(last);
        let answer = self.get_retrying(url, headers).await;
        if answer.is_ok() {
            *gate.lock().await = Some(std::time::Instant::now());
        }
        answer
    }

    async fn get_retrying(
        &self,
        url: &str,
        headers: &[(String, String)],
    ) -> anyhow::Result<Answer> {
        let failed = match self.get_once(url, headers).await {
            Err(Failure::Connection(_)) => {
                tracing::debug!("http: asking again after a failed connection");
                self.get_once(url, headers).await
            }
            result => result,
        };
        failed.map_err(|failure| match failure {
            Failure::Connection(error) => {
                tracing::debug!("http: {error:#}");
                anyhow::Error::new(unreached(&error))
            }
            Failure::Other(error) => error,
        })
    }

    async fn get_once(&self, url: &str, headers: &[(String, String)]) -> Result<Answer, Failure> {
        let mut request = hyper::Request::get(url)
            .body(Empty::<Bytes>::new())
            .context(words!(http_not_address = "not an address"))
            .map_err(Failure::Other)?;
        let map = request.headers_mut();
        map.insert(USER_AGENT, self.user_agent.clone());
        for (name, value) in headers {
            let name = HeaderName::from_bytes(name.as_bytes()).map_err(Failure::other)?;
            map.insert(name, HeaderValue::from_str(value).map_err(Failure::other)?);
        }
        let response = self
            .client
            .request(request)
            .await
            .map_err(Failure::Connection)?;
        let (parts, body) = response.into_parts();
        let body = Limited::new(body, self.max_body)
            .collect()
            .await
            .map_err(|error| {
                tracing::debug!("http: the answer was not read whole: {error}");
                Failure::Other(anyhow::anyhow!(
                    if error.is::<http_body_util::LengthLimitError>() {
                        words!(
                            http_too_large = "the server's answer is larger than expected",
                            note = "Why a request failed: what the server sent is larger than what is read of it."
                        )
                    } else {
                        broke_off()
                    }
                ))
            })?
            .to_bytes()
            .to_vec();
        Ok(Answer {
            status: parts.status.as_u16(),
            headers: parts.headers,
            body,
            version: parts.version,
        })
    }
}

impl Http {
    /// GET `url` and hand its body to `write` piece by piece as it comes,
    /// told first its length where the server says it (`length`): a file
    /// larger than any answer held in memory (a model pack). Redirects are
    /// followed (five at most), never from `https` to `http`. The answer
    /// has no deadline of its own, only a server that sends nothing for
    /// 30 s (`STALL`), or one that does not answer the request within the
    /// client's deadline, is given up; `cancel` is looked at every quarter
    /// of a second (`LOOK`) while it waits, for a connection, for the
    /// answer or for the body, and between pieces. Returns the bytes
    /// written.
    ///
    /// # Errors
    /// No answer, an answer not 200 (said by its status), a server that
    /// stalled, a cancel, or what `write` refused.
    pub async fn download(
        &self,
        url: &str,
        cancel: &skwir_core::cancel::CancelToken,
        length: &mut (dyn FnMut(Option<u64>) + Send),
        write: &mut (dyn FnMut(&[u8]) -> anyhow::Result<()> + Send),
    ) -> anyhow::Result<u64> {
        use hyper::header::{CONTENT_LENGTH, LOCATION};
        let mut uri: hyper::Uri = url
            .parse()
            .context(words!(http_not_address = "not an address"))?;
        let mut redirects = 0;
        let response = loop {
            let mut request = hyper::Request::get(uri.clone())
                .body(Empty::<Bytes>::new())
                .context(words!(http_not_address = "not an address"))?;
            request
                .headers_mut()
                .insert(USER_AGENT, self.user_agent.clone());
            let response = self
                .answer(self.client.request(request), cancel)
                .await?
                .map_err(|error| {
                    tracing::debug!("http: {error:#}");
                    anyhow::Error::new(unreached(&error))
                })?;
            if !response.status().is_redirection() {
                break response;
            }
            redirects += 1;
            let next = response
                .headers()
                .get(LOCATION)
                .and_then(|value| value.to_str().ok())
                .and_then(|location| resolve(&uri, location));
            match next {
                Some(next) if redirects <= REDIRECTS && !downgrades(&uri, &next) => uri = next,
                _ => {
                    return Err(anyhow::anyhow!(words!(
                        http_bad_redirect =
                            "the server sent the request elsewhere, where it is not followed",
                        note = "Why a download failed: the server redirected it too many times, nowhere, or from a secure address to one that is not."
                    )));
                }
            }
        };
        let status = response.status().as_u16();
        if status != 200 {
            return Err(anyhow::anyhow!(words!(
                http_status = "the server answered { $status }",
                status = status.to_string(),
                note = "Why a download failed: the server's answer is not the file. status: its HTTP status, a number (404: not found)."
            )));
        }
        length(
            response
                .headers()
                .get(CONTENT_LENGTH)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.parse().ok()),
        );
        let mut body = response.into_body();
        let mut written = 0u64;
        let mut waited = Duration::ZERO;
        loop {
            if cancel.is_cancelled() {
                return Err(anyhow::anyhow!(stopped()));
            }
            let Ok(frame) = tokio::time::timeout(LOOK, body.frame()).await else {
                waited += LOOK;
                if waited >= STALL {
                    return Err(anyhow::anyhow!(words!(
                        http_stalled = "the server stopped sending",
                        note = "Why a download failed: nothing came from the server for a while."
                    )));
                }
                continue;
            };
            waited = Duration::ZERO;
            let Some(frame) = frame else {
                return Ok(written);
            };
            let frame = frame.map_err(|error| {
                tracing::debug!("http: the download broke off: {error}");
                anyhow::anyhow!(broke_off())
            })?;
            if let Ok(data) = frame.into_data() {
                write(&data)?;
                written += data.len() as u64;
            }
        }
    }

    /// What `request` answers (a download's request, from its connection
    /// to its answer's head), `cancel` looked at every quarter of a second
    /// while it waits: a server that accepts and never answers holds a
    /// download only until it is cancelled or the client's deadline is
    /// past.
    async fn answer<T>(
        &self,
        request: impl std::future::Future<Output = T>,
        cancel: &skwir_core::cancel::CancelToken,
    ) -> anyhow::Result<T> {
        let mut request = std::pin::pin!(request);
        let given_up = tokio::time::Instant::now() + self.deadline;
        loop {
            if cancel.is_cancelled() {
                return Err(anyhow::anyhow!(stopped()));
            }
            let left = given_up.saturating_duration_since(tokio::time::Instant::now());
            if left.is_zero() {
                return Err(anyhow::anyhow!(words!(
                    http_timed_out = "the server did not answer in time"
                )));
            }
            if let Ok(answered) = tokio::time::timeout(LOOK.min(left), request.as_mut()).await {
                return Ok(answered);
            }
        }
    }
}

/// Why a download ended: it was cancelled.
fn stopped() -> skwir_core::words::Words {
    words!(
        http_cancelled = "the download was stopped",
        note = "Why a download ended: it was cancelled."
    )
}

/// `location` (absolute, or relative to `base`) as an address.
fn resolve(base: &hyper::Uri, location: &str) -> Option<hyper::Uri> {
    let uri: hyper::Uri = location.parse().ok()?;
    if uri.scheme().is_some() {
        return Some(uri);
    }
    let mut parts = hyper::http::uri::Parts::default();
    parts.scheme = base.scheme().cloned();
    parts.authority = base.authority().cloned();
    parts.path_and_query = uri.path_and_query().cloned();
    hyper::Uri::from_parts(parts).ok()
}

/// Whether going from `from` to `to` leaves a secure address for one
/// that is not.
fn downgrades(from: &hyper::Uri, to: &hyper::Uri) -> bool {
    from.scheme_str() == Some("https") && to.scheme_str() != Some("https")
}

/// Why a request got no answer: its connection (none made, or one lost
/// before the answer), tried once more; or anything else.
enum Failure {
    Connection(hyper_util::client::legacy::Error),
    Other(anyhow::Error),
}

impl Failure {
    fn other(error: impl Into<anyhow::Error>) -> Failure {
        Failure::Other(error.into())
    }
}

/// Why no connection to the server answered, in Skwir's words, from what
/// the network library and the system said (`error` and its causes).
fn unreached(error: &hyper_util::client::legacy::Error) -> skwir_core::words::Words {
    use std::io::ErrorKind as K;
    let not_secure = || {
        words!(
            http_not_secure = "no secure connection to the server could be made",
            note = "Why a request failed: the server's certificate, or its encryption, was not accepted."
        )
    };
    let mut cause: Option<&(dyn std::error::Error + 'static)> = Some(error);
    while let Some(link) = cause {
        if link.is::<rustls::Error>() {
            return not_secure();
        }
        if link.is::<proxy::Unspoken>() {
            return words!(
                http_proxy_unspoken =
                    "the proxy set is reached through TLS, which Skwir does not support",
                note = "Why a request failed: the proxy the user set (an https:// address) is one Skwir cannot use."
            );
        }
        let io = link.downcast_ref::<std::io::Error>();
        match io.map(std::io::Error::kind) {
            Some(K::ConnectionRefused) => {
                return words!(
                    http_refused = "the server refused the connection",
                    note = "Why a request failed: nothing listens at the server's address."
                );
            }
            Some(K::NetworkUnreachable | K::HostUnreachable | K::NetworkDown) => {
                return words!(
                    http_no_route = "the network does not reach the server",
                    note = "Why a request failed: no network, or none that leads to the server."
                );
            }
            _ => {}
        }
        // An io error's `source` is its inner error's own: the inner one
        // (a TLS error the connector wrapped) is the next link.
        cause = match io.and_then(std::io::Error::get_ref) {
            Some(inner) => Some(inner),
            None => link.source(),
        };
    }
    if error.is_connect() {
        words!(
            http_unreachable = "the server could not be reached",
            note = "Why a request failed: no connection to it could be made (its name not found, for one)."
        )
    } else {
        broke_off()
    }
}

/// A connection lost before the whole answer came.
fn broke_off() -> skwir_core::words::Words {
    words!(
        http_broke_off = "the connection to the server broke off",
        note =
            "Why a request failed: the connection was lost before the server's whole answer came."
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use hyper::service::service_fn;
    use tokio::net::TcpListener;

    /// A local HTTPS server speaking HTTP/2 (and HTTP/1.1), with the test
    /// certificate: each answer after `delay`, counting connections and the
    /// requests that came in HTTP/2.
    async fn server(delay: Duration) -> (String, Arc<AtomicUsize>, Arc<AtomicUsize>) {
        use rustls::pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};
        let certs: Vec<_> = CertificateDer::pem_slice_iter(include_bytes!("testdata/server.pem"))
            .collect::<Result<_, _>>()
            .unwrap();
        let key = PrivateKeyDer::from_pem_slice(include_bytes!("testdata/server.key")).unwrap();
        let mut tls = rustls::ServerConfig::builder_with_provider(super::tls_provider())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(certs, key)
            .unwrap();
        tls.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
        let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(tls));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!(
            "https://localhost:{}",
            listener.local_addr().unwrap().port()
        );
        let (connections, h2) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (counted, h2_counted) = (Arc::clone(&connections), Arc::clone(&h2));
        tokio::spawn(async move {
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                counted.fetch_add(1, Ordering::SeqCst);
                let (acceptor, h2) = (acceptor.clone(), Arc::clone(&h2_counted));
                tokio::spawn(async move {
                    let stream = acceptor.accept(stream).await.unwrap();
                    let service =
                        service_fn(move |request: hyper::Request<hyper::body::Incoming>| {
                            let h2 = Arc::clone(&h2);
                            async move {
                                if request.version() == hyper::Version::HTTP_2 {
                                    h2.fetch_add(1, Ordering::SeqCst);
                                }
                                tokio::time::sleep(delay).await;
                                let agent = request
                                    .headers()
                                    .get("user-agent")
                                    .map(|v| v.to_str().unwrap().to_owned())
                                    .unwrap_or_default();
                                Ok::<_, std::convert::Infallible>(hyper::Response::new(
                                    http_body_util::Full::new(Bytes::from(agent)),
                                ))
                            }
                        });
                    let _ = hyper_util::server::conn::auto::Builder::new(TokioExecutor::new())
                        .serve_connection(hyper_util::rt::TokioIo::new(stream), service)
                        .await;
                });
            }
        });
        (address, connections, h2)
    }

    /// A local HTTPS server of downloads: `/file` is `body`, `/moved`
    /// redirects to it, `/plain` redirects to an `http` address, anything
    /// else is not found.
    pub(crate) async fn files(body: &'static [u8]) -> String {
        use rustls::pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};
        let certs: Vec<_> = CertificateDer::pem_slice_iter(include_bytes!("testdata/server.pem"))
            .collect::<Result<_, _>>()
            .unwrap();
        let key = PrivateKeyDer::from_pem_slice(include_bytes!("testdata/server.key")).unwrap();
        let mut tls = rustls::ServerConfig::builder_with_provider(super::tls_provider())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(certs, key)
            .unwrap();
        tls.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
        let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(tls));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!(
            "https://localhost:{}",
            listener.local_addr().unwrap().port()
        );
        tokio::spawn(async move {
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                let acceptor = acceptor.clone();
                tokio::spawn(async move {
                    let stream = acceptor.accept(stream).await.unwrap();
                    let service = service_fn(
                        move |request: hyper::Request<hyper::body::Incoming>| async move {
                            let answer = hyper::Response::builder();
                            let answer = match request.uri().path() {
                                "/file" => answer.status(200),
                                "/moved" => answer.status(302).header("location", "/file"),
                                "/plain" => answer
                                    .status(302)
                                    .header("location", "http://localhost:1/file"),
                                _ => answer.status(404),
                            };
                            let body = if request.uri().path() == "/file" {
                                Bytes::from_static(body)
                            } else {
                                Bytes::new()
                            };
                            Ok::<_, std::convert::Infallible>(
                                answer.body(http_body_util::Full::new(body)).unwrap(),
                            )
                        },
                    );
                    let _ = hyper_util::server::conn::auto::Builder::new(TokioExecutor::new())
                        .serve_connection(hyper_util::rt::TokioIo::new(stream), service)
                        .await;
                });
            }
        });
        address
    }

    /// What a download of `url` wrote and was told of its length.
    async fn downloaded(
        url: &str,
        cancel: &skwir_core::cancel::CancelToken,
    ) -> anyhow::Result<(Vec<u8>, Option<u64>)> {
        let mut got = Vec::new();
        let mut told = None;
        client()
            .download(url, cancel, &mut |length| told = length, &mut |piece| {
                got.extend_from_slice(piece);
                Ok(())
            })
            .await?;
        Ok((got, told))
    }

    /// A download is handed its body as it comes, its length told first,
    /// through a redirect; a redirect from `https` to `http` is not
    /// followed, a file not found is said by its status, and a cancelled
    /// download ends.
    #[tokio::test]
    async fn a_download_follows_a_redirect_and_hands_its_body() {
        static BODY: [u8; 300_000] = [7; 300_000];
        let address = files(&BODY).await;
        let cancel = skwir_core::cancel::CancelToken::new();
        let (got, told) = downloaded(&format!("{address}/moved"), &cancel)
            .await
            .unwrap();
        assert_eq!(got.len(), BODY.len());
        assert_eq!(told, Some(BODY.len() as u64));
        let plain = downloaded(&format!("{address}/plain"), &cancel).await;
        assert_eq!(
            said(plain),
            "the server sent the request elsewhere, where it is not followed"
        );
        let missing = downloaded(&format!("{address}/gone"), &cancel).await;
        assert_eq!(said(missing), "the server answered 404");
        cancel.cancel();
        let stopped = downloaded(&format!("{address}/file"), &cancel).await;
        assert_eq!(said(stopped), "the download was stopped");
    }

    /// A server that accepts and never answers (no handshake, or no answer
    /// to the request) holds a download only until it is cancelled: the
    /// cancel is seen within a quarter of a second, long before the
    /// client's deadline (15 s).
    #[tokio::test]
    async fn a_download_waiting_for_an_answer_is_cancelled_at_once() {
        // Accepts, then holds each connection: no handshake.
        let silent = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mute = format!(
            "https://localhost:{}/file",
            silent.local_addr().unwrap().port()
        );
        tokio::spawn(async move {
            let mut held = Vec::new();
            loop {
                let (stream, _) = silent.accept().await.unwrap();
                held.push(stream);
            }
        });
        // Shakes hands and reads the request, then answers an hour later.
        let (slow, _, _) = server(Duration::from_secs(3600)).await;
        for url in [mute, format!("{slow}/file")] {
            let cancel = skwir_core::cancel::CancelToken::new();
            let stopping = cancel.clone();
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(300)).await;
                stopping.cancel();
            });
            let started = std::time::Instant::now();
            let stopped = downloaded(&url, &cancel).await;
            let took = started.elapsed();
            assert_eq!(said(stopped), "the download was stopped", "{url}");
            assert!(took < Duration::from_secs(3), "{url}: {took:?}");
        }
    }

    /// What trusts the test's certificate authority, and only it.
    fn test_tls() -> rustls::ClientConfig {
        use rustls::pki_types::{CertificateDer, pem::PemObject};
        let mut roots = rustls::RootCertStore::empty();
        for cert in CertificateDer::pem_slice_iter(include_bytes!("testdata/ca.pem")) {
            roots.add(cert.unwrap()).unwrap();
        }
        rustls::ClientConfig::builder_with_provider(super::tls_provider())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(roots)
            .with_no_client_auth()
    }

    /// A client trusting the test's certificate authority, and only it,
    /// through no proxy.
    pub(crate) fn client() -> Http {
        Http::with(test_tls(), "skwir/test", proxy::Settings::none()).unwrap()
    }

    /// The same, through the proxy at `proxy` but for the hosts `except`
    /// names, as the variables set them.
    fn proxied(proxy: &str, except: &str) -> Http {
        Http::with(
            test_tls(),
            "skwir/test",
            proxy::Settings::named(proxy, except),
        )
        .unwrap()
    }

    /// A local HTTP proxy: each `CONNECT` it is asked, with its
    /// `Proxy-Authorization`, tunnelled to where it names.
    async fn connect_proxy() -> (String, Arc<std::sync::Mutex<Vec<String>>>) {
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("127.0.0.1:{}", listener.local_addr().unwrap().port());
        let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
        let noted = Arc::clone(&asked);
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let noted = Arc::clone(&noted);
                tokio::spawn(async move {
                    let mut head = Vec::new();
                    while !head.ends_with(b"\r\n\r\n") {
                        let mut byte = [0];
                        if stream.read(&mut byte).await.unwrap() == 0 {
                            return;
                        }
                        head.push(byte[0]);
                    }
                    let head = String::from_utf8(head).unwrap();
                    let target = head.split(' ').nth(1).unwrap().to_owned();
                    // A header's name in any case, as HTTP reads it.
                    let auth = head
                        .lines()
                        .find_map(|line| {
                            let (name, value) = line.split_once(": ")?;
                            name.eq_ignore_ascii_case("proxy-authorization")
                                .then_some(value)
                        })
                        .unwrap_or("none")
                        .to_owned();
                    noted.lock().unwrap().push(format!("{target} {auth}"));
                    let mut server =
                        tokio::net::TcpStream::connect(target.replace("localhost", "127.0.0.1"))
                            .await
                            .unwrap();
                    stream
                        .write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
                        .await
                        .unwrap();
                    let _ = tokio::io::copy_bidirectional(&mut stream, &mut server).await;
                });
            }
        });
        (address, asked)
    }

    /// A request goes through the proxy the variables set, in a tunnel
    /// the proxy is asked for with the user's name and password; one the
    /// list of exceptions names goes straight.
    #[tokio::test]
    async fn a_request_goes_through_the_proxy_set() {
        let (address, _, _) = server(Duration::ZERO).await;
        let (proxy, asked) = connect_proxy().await;
        let http = proxied(&format!("http://someone:it%27s@{proxy}"), "");
        let answer = http
            .get(&format!("{address}/0/0/0.png"), &[])
            .await
            .unwrap();
        assert_eq!(answer.status, 200);
        assert_eq!(answer.body, b"skwir/test");
        let port = address.rsplit(':').next().unwrap();
        // `someone:it's`, as a proxy reads it.
        assert_eq!(
            *asked.lock().unwrap(),
            [format!("localhost:{port} Basic c29tZW9uZTppdCdz")]
        );
        let straight = proxied(&format!("http://{proxy}"), "localhost");
        let answer = straight
            .get(&format!("{address}/0/0/0.png"), &[])
            .await
            .unwrap();
        assert_eq!(answer.status, 200);
        assert_eq!(asked.lock().unwrap().len(), 1, "not through the proxy");
    }

    #[tokio::test]
    async fn a_view_of_tiles_travels_at_once_on_one_connection() {
        // Long beside a connection's own start (TLS took 0.5 s on Windows'
        // runner): what is measured is how many delays the tiles wait.
        let delay = Duration::from_millis(400);
        let (address, connections, h2) = server(delay).await;
        let http = Arc::new(client());
        let started = std::time::Instant::now();
        let requests: Vec<_> = (0..12)
            .map(|i| {
                let (http, url) = (Arc::clone(&http), format!("{address}/3/{i}/1.png"));
                tokio::spawn(async move { http.get(&url, &[]).await.unwrap() })
            })
            .collect();
        for request in requests {
            let answer = request.await.unwrap();
            assert_eq!(answer.status, 200);
            assert_eq!(answer.version, hyper::Version::HTTP_2);
            assert_eq!(answer.body, b"skwir/test");
        }
        let took = started.elapsed();
        // Twelve tiles in about one server delay, not twelve (or six, on
        // two connections), and all on one connection.
        assert!(took < delay * 4, "{took:?}");
        assert_eq!(h2.load(Ordering::SeqCst), 12);
        assert_eq!(connections.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_server_header_replaces_skwir_s_user_agent() {
        let (address, _, _) = server(Duration::ZERO).await;
        let answer = client()
            .get(
                &format!("{address}/0/0/0.png"),
                &[("User-Agent".into(), "Mine/1".into())],
            )
            .await
            .unwrap();
        assert_eq!(answer.body, b"Mine/1");
    }

    /// A client limited to fewer bytes than the answer refuses it, and one
    /// limited to less time than the server takes gives up.
    #[tokio::test]
    async fn a_limited_client_reads_no_more_and_waits_no_longer() {
        let (address, _, _) = server(Duration::ZERO).await;
        let small = client().limited(DEADLINE, 4);
        let refused = small.get(&format!("{address}/a"), &[]).await;
        assert_eq!(said(refused), "the server's answer is larger than expected");
        let enough = client().limited(DEADLINE, 64);
        assert_eq!(
            enough.get(&format!("{address}/a"), &[]).await.unwrap().body,
            b"skwir/test"
        );
        let (slow, _, _) = server(Duration::from_secs(5)).await;
        let impatient = client().limited(Duration::from_millis(100), 64);
        let started = std::time::Instant::now();
        assert!(impatient.get(&format!("{slow}/a"), &[]).await.is_err());
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    /// The deadline is the whole request's: the wait for another
    /// request's connection to the same server counts.
    #[tokio::test]
    async fn the_deadline_counts_the_wait_for_another_request() {
        let (address, _, _) = server(Duration::from_millis(800)).await;
        let http = Arc::new(client().limited(Duration::from_millis(1200), 64));
        let first = {
            let (http, url) = (Arc::clone(&http), format!("{address}/1"));
            tokio::spawn(async move { http.get(&url, &[]).await })
        };
        // The first goes alone, the second waits for its connection.
        tokio::time::sleep(Duration::from_millis(50)).await;
        let second = http.get(&format!("{address}/2"), &[]).await;
        assert!(first.await.unwrap().is_ok());
        assert!(second.is_err(), "800 ms waited, then 800 more: past 1200");
    }

    #[tokio::test]
    async fn a_certificate_the_client_does_not_trust_is_refused() {
        if skwir_core::system::under_wine("Windows' certificate checks") {
            return;
        }
        let (address, _, _) = server(Duration::ZERO).await;
        // The system's authorities never signed the test's certificate.
        let http = Http::system("skwir/test").unwrap();
        assert_eq!(
            said(http.get(&format!("{address}/0/0/0.png"), &[]).await),
            "no secure connection to the server could be made"
        );
    }

    /// Why no answer came is said in Skwir's words, never the network
    /// library's: a server that refuses the connection says so.
    #[tokio::test]
    async fn a_refused_connection_is_said_in_skwirs_words() {
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = closed.local_addr().unwrap().port();
        drop(closed);
        let http = client();
        assert_eq!(
            said(http.get(&format!("http://127.0.0.1:{port}/a"), &[]).await),
            "the server refused the connection"
        );
    }

    /// What a failed request says, in English.
    fn said<T>(answer: anyhow::Result<T>) -> String {
        match answer {
            Ok(_) => panic!("answered"),
            Err(error) => skwir_core::words::Words::of_error(error).english(),
        }
    }
}
