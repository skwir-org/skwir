//! The proxy a request goes through, as the user set it: the variables
//! curl reads (`https_proxy`, `all_proxy`, `no_proxy`) where any is set,
//! else the system's settings, read again for each connection opened, as
//! they change with the network: on Linux the desktop's, resolved by its
//! portal (`ProxyResolver.Lookup`, which reads GNOME's or KDE's settings
//! and a configuration script); on Windows its Internet settings
//! (`ProxyServer`, one proxy for all or one per protocol, and
//! `ProxyOverride`), read here; on macOS hyper-util's reading of its
//! dynamic store, the HTTP and HTTPS proxies alone (neither its
//! exceptions nor its SOCKS proxy). Neither's configuration script nor
//! its automatic discovery (PAC, WPAD) is read (`docs/PORTING.md`,
//! Proxies). An HTTP proxy carries a connection in a `CONNECT` tunnel; a
//! SOCKS proxy (4, 4a, 5, 5h) carries it too. A proxy reached in TLS
//! (`https://`) is not one Skwir speaks to: the portal's list goes on past
//! it, and one named alone fails, saying so.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use hyper::Uri;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::client::legacy::connect::proxy::{SocksV4, SocksV5, Tunnel};
use hyper_util::client::proxy::matcher::{Intercept, Matcher};
use hyper_util::rt::TokioIo;
use tokio::net::TcpStream;
use tower_service::Service;

type Error = Box<dyn std::error::Error + Send + Sync>;

/// How a connection to a server is made.
#[derive(Debug)]
pub(super) enum Route {
    Direct,
    Through(Intercept),
}

/// Where the user's settings for proxies are read.
pub(super) struct Settings {
    /// The variables, read once: they do not change while Skwir runs.
    variables: Matcher,
    /// Whether any names a proxy: then they alone decide, `no_proxy`
    /// included, as for curl.
    set: bool,
}

impl Settings {
    pub(super) fn read() -> Settings {
        const NAMES: [&str; 6] = [
            "ALL_PROXY",
            "all_proxy",
            "HTTPS_PROXY",
            "https_proxy",
            "HTTP_PROXY",
            "http_proxy",
        ];
        Settings {
            variables: Matcher::from_env(),
            set: NAMES
                .iter()
                .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty())),
        }
    }

    /// No proxy: a test's server on this machine.
    #[cfg(test)]
    pub(super) fn none() -> Settings {
        Settings {
            variables: Matcher::builder().build(),
            set: true,
        }
    }

    /// The proxy at `proxy` but for the hosts `except` names, as the
    /// variables would set them.
    #[cfg(test)]
    pub(super) fn named(proxy: &str, except: &str) -> Settings {
        Settings {
            variables: Matcher::builder()
                .all(proxy.to_owned())
                .no(except.to_owned())
                .build(),
            set: true,
        }
    }

    /// The route to `dst`: on a worker of its own where the system is
    /// asked (the portal waits on the bus).
    pub(super) async fn route(&self, dst: &Uri) -> Route {
        if self.set {
            return self
                .variables
                .intercept(dst)
                .map_or(Route::Direct, Route::Through);
        }
        let dst = dst.clone();
        tokio::task::spawn_blocking(move || system(&dst))
            .await
            .unwrap_or(Route::Direct)
    }
}

/// What the system's settings say of `dst`.
#[cfg(target_os = "macos")]
fn system(dst: &Uri) -> Route {
    Matcher::from_system()
        .intercept(dst)
        .map_or(Route::Direct, Route::Through)
}

/// What Windows' Internet settings say of `dst`, where a proxy is on.
#[cfg(windows)]
fn system(dst: &Uri) -> Route {
    use crate::windows::{classes::user_value, style::dword};
    const SETTINGS: &str = r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";
    if dword(SETTINGS, "ProxyEnable").unwrap_or(0) == 0 {
        return Route::Direct;
    }
    let Some(server) = user_value(SETTINGS, "ProxyServer") else {
        return Route::Direct;
    };
    let except = user_value(SETTINGS, "ProxyOverride").unwrap_or_default();
    internet_settings(&server, &except, dst)
}

/// `ProxyServer` and `ProxyOverride` of Windows' Internet settings, for
/// `dst`. The server is one proxy for all (`host:port`), or one per
/// protocol where "Use the same proxy server for all protocols" is off
/// (`http=host:port;https=host:port;socks=host:port`): the SOCKS one,
/// version 4 as Windows speaks it, for what has none of its own. The
/// exceptions, `;` apart, are hosts (`*.example.org`, `10.*`) and
/// `<local>`, every host whose name holds no dot.
#[cfg(any(windows, test))]
fn internet_settings(server: &str, except: &str, dst: &Uri) -> Route {
    let entries = || except.split(';').map(str::trim).filter(|e| !e.is_empty());
    let local = entries().any(|entry| entry.eq_ignore_ascii_case("<local>"));
    if local
        && dst
            .host()
            .is_some_and(|host| !host.contains(['.', ':', '[']))
    {
        return Route::Direct;
    }
    let no = entries()
        .filter(|entry| !entry.eq_ignore_ascii_case("<local>"))
        .map(|entry| wildcard_to_cidr(entry).unwrap_or_else(|| entry.replace("*.", "")))
        .collect::<Vec<_>>()
        .join(",");
    let mut builder = Matcher::builder().no(no);
    if server.contains('=') {
        let (mut http, mut https, mut socks) = (None, None, None);
        for entry in server.split(';') {
            let Some((protocol, at)) = entry.split_once('=') else {
                continue;
            };
            let at = at.trim();
            if at.is_empty() {
                continue;
            }
            match protocol.trim().to_ascii_lowercase().as_str() {
                "http" => http = Some(at.to_owned()),
                "https" => https = Some(at.to_owned()),
                "socks" if at.contains("://") => socks = Some(at.to_owned()),
                "socks" => socks = Some(format!("socks4://{at}")),
                _ => {}
            }
        }
        if let Some(http) = http.or_else(|| socks.clone()) {
            builder = builder.http(http);
        }
        if let Some(https) = https.or(socks) {
            builder = builder.https(https);
        }
    } else {
        builder = builder.all(server.trim().to_owned());
    }
    builder
        .build()
        .intercept(dst)
        .map_or(Route::Direct, Route::Through)
}

/// An exception of addresses (`10.*`, `192.168.*`) as the range it names
/// (`10.0.0.0/8`), which the matcher reads.
#[cfg(any(windows, test))]
fn wildcard_to_cidr(entry: &str) -> Option<String> {
    let parts: Vec<&str> = entry.split('.').collect();
    let wildcard = parts.iter().position(|part| *part == "*")?;
    if wildcard == 0 || wildcard > 3 || parts[wildcard..].iter().any(|part| *part != "*") {
        return None;
    }
    let mut octets = [0u8; 4];
    for (octet, part) in octets.iter_mut().zip(&parts[..wildcard]) {
        *octet = part.parse().ok()?;
    }
    let [a, b, c, d] = octets;
    Some(format!("{a}.{b}.{c}.{d}/{}", wildcard * 8))
}

/// What the desktop's portal says of `dst`: the first proxy of its list
/// Skwir speaks to, or none (`direct://`, or no portal).
#[cfg(target_os = "linux")]
fn system(dst: &Uri) -> Route {
    use std::time::Duration;
    /// How long the portal may take: a configuration script it runs, at
    /// most.
    const PATIENCE: Duration = Duration::from_secs(5);
    // A connection of its own, given up on after a while: a portal that
    // hangs would hold a call on the shared one for good (`AGENTS.md`).
    let answer = zbus::blocking::connection::Builder::session()
        .map(|builder| builder.method_timeout(PATIENCE))
        .and_then(zbus::blocking::connection::Builder::build)
        .and_then(|bus| {
            bus.call_method(
                Some("org.freedesktop.portal.Desktop"),
                "/org/freedesktop/portal/desktop",
                Some("org.freedesktop.portal.ProxyResolver"),
                "Lookup",
                &(dst.to_string(),),
            )
        })
        .and_then(|reply| reply.body().deserialize::<Vec<String>>());
    match answer {
        Ok(proxies) => first_usable(&proxies, dst),
        Err(error) => {
            tracing::debug!("the proxy for a request: {error}");
            Route::Direct
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn system(_dst: &Uri) -> Route {
    Route::Direct
}

/// The first of the portal's `proxies` for `dst` Skwir speaks to: `GLib`'s
/// and libproxy's `socks://` is SOCKS 5, names resolved by the proxy; one
/// reached in TLS (`https://`) is passed over.
#[cfg(any(target_os = "linux", test))]
fn first_usable(proxies: &[String], dst: &Uri) -> Route {
    for proxy in proxies {
        if proxy.starts_with("direct://") {
            return Route::Direct;
        }
        if proxy
            .get(..8)
            .is_some_and(|scheme| scheme.eq_ignore_ascii_case("https://"))
        {
            continue;
        }
        let proxy = match proxy.strip_prefix("socks://") {
            Some(rest) => format!("socks5h://{rest}"),
            None => proxy.clone(),
        };
        if let Some(through) = Matcher::builder().all(proxy).build().intercept(dst) {
            return Route::Through(through);
        }
    }
    Route::Direct
}

/// The connector under TLS: straight to the server, or through the proxy
/// the settings name for it.
#[derive(Clone)]
pub(super) struct Proxied {
    direct: HttpConnector,
    settings: Arc<Settings>,
}

impl Proxied {
    pub(super) fn new(settings: Settings) -> Proxied {
        let mut direct = HttpConnector::new();
        // TLS goes over it: the scheme is the TLS connector's to check.
        direct.enforce_http(false);
        Proxied {
            direct,
            settings: Arc::new(settings),
        }
    }
}

impl Service<Uri> for Proxied {
    type Response = TokioIo<TcpStream>;
    type Error = Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Error>> {
        self.direct.poll_ready(cx).map_err(Into::into)
    }

    fn call(&mut self, dst: Uri) -> Self::Future {
        let mut direct = self.direct.clone();
        let settings = Arc::clone(&self.settings);
        Box::pin(async move {
            match settings.route(&dst).await {
                Route::Direct => direct.call(dst).await.map_err(Into::into),
                Route::Through(proxy) => through(&proxy, direct, dst).await,
            }
        })
    }
}

/// A connection to `dst` through `proxy`.
async fn through(
    proxy: &Intercept,
    direct: HttpConnector,
    dst: Uri,
) -> Result<TokioIo<TcpStream>, Error> {
    let at = proxy.uri().clone();
    let auth = proxy
        .raw_auth()
        .map(|(user, password)| (user.to_owned(), password.to_owned()));
    let scheme = at.scheme_str().map(str::to_owned);
    match scheme.as_deref() {
        Some("http") => {
            let mut tunnel = Tunnel::new(at, direct);
            if let Some(auth) = proxy.basic_auth() {
                tunnel = tunnel.with_auth(auth.clone());
            }
            tunnel.call(dst).await.map_err(Into::into)
        }
        Some(scheme @ ("socks5" | "socks5h")) => {
            let mut socks = SocksV5::new(at, direct).local_dns(scheme == "socks5");
            if let Some((user, password)) = auth {
                socks = socks.with_auth(user, password);
            }
            socks.call(dst).await.map_err(Into::into)
        }
        Some(scheme @ ("socks4" | "socks4a")) => SocksV4::new(at, direct)
            .local_dns(scheme == "socks4")
            .call(dst)
            .await
            .map_err(Into::into),
        _ => Err(Box::new(Unspoken)),
    }
}

/// A proxy Skwir does not speak to (one reached in TLS).
#[derive(Debug)]
pub(super) struct Unspoken;

impl std::fmt::Display for Unspoken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a proxy reached in TLS is not supported")
    }
}

impl std::error::Error for Unspoken {}

#[cfg(test)]
mod tests {
    use super::*;

    /// The portal's answers, as `GLib` and libproxy write them.
    #[test]
    fn the_first_proxy_skwir_speaks_to_is_taken() {
        let dst: Uri = "https://tiles.example.org/1/2/3.png".parse().unwrap();
        let route = |proxies: &[&str]| {
            first_usable(
                &proxies.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>(),
                &dst,
            )
        };
        assert!(matches!(route(&["direct://"]), Route::Direct));
        assert!(matches!(route(&[]), Route::Direct));
        let Route::Through(http) = route(&["http://proxy.example:3128"]) else {
            panic!("an HTTP proxy");
        };
        assert_eq!(http.uri().to_string(), "http://proxy.example:3128/");
        assert!(http.basic_auth().is_none());
        let Route::Through(socks) = route(&[
            "ftp://no.example",
            "socks://someone:s%40y@socks.example:1080",
        ]) else {
            panic!("a SOCKS proxy");
        };
        assert_eq!(socks.uri().scheme_str(), Some("socks5h"));
        assert_eq!(socks.raw_auth(), Some(("someone", "s@y")));
        // One reached in TLS is passed over, for the next or none.
        let Route::Through(next) = route(&["https://tls.example:443", "http://proxy.example:3128"])
        else {
            panic!("the HTTP proxy after");
        };
        assert_eq!(next.uri().to_string(), "http://proxy.example:3128/");
        assert!(matches!(
            route(&["HTTPS://tls.example:443", "direct://"]),
            Route::Direct
        ));
    }

    /// Windows' Internet settings: one proxy for all, or one per protocol
    /// (the SOCKS one, version 4, for what has none), and the exceptions,
    /// `<local>` and addresses by their wildcards.
    #[test]
    fn windows_internet_settings_are_read_whole() {
        let page: Uri = "https://tiles.example.org/1/2/3.png".parse().unwrap();
        let plain: Uri = "http://updates.example.org/latest".parse().unwrap();
        let through =
            |server: &str, except: &str, dst: &Uri| match internet_settings(server, except, dst) {
                Route::Through(proxy) => Some(proxy.uri().to_string()),
                Route::Direct => None,
            };
        assert_eq!(
            through("proxy.example:3128", "", &page).as_deref(),
            Some("http://proxy.example:3128/")
        );
        let per_protocol = "http=web.example:80;https=secure.example:8443;ftp=old.example:21";
        assert_eq!(
            through(per_protocol, "", &page).as_deref(),
            Some("http://secure.example:8443/")
        );
        assert_eq!(
            through(per_protocol, "", &plain).as_deref(),
            Some("http://web.example:80/")
        );
        let with_socks = "http=web.example:80;socks=socks.example:1080";
        assert_eq!(
            through(with_socks, "", &page).as_deref(),
            Some("socks4://socks.example:1080/")
        );
        assert_eq!(
            through(with_socks, "", &plain).as_deref(),
            Some("http://web.example:80/")
        );
        assert_eq!(through("ftp=old.example:21", "", &page), None);
        let except = "*.example.org;10.*;<local>";
        assert_eq!(through("proxy.example:3128", except, &page), None);
        let address: Uri = "http://10.1.2.3/x".parse().unwrap();
        assert_eq!(through("proxy.example:3128", except, &address), None);
        let local: Uri = "http://intranet/x".parse().unwrap();
        assert_eq!(through("proxy.example:3128", except, &local), None);
        assert!(through("proxy.example:3128", "*.example.org", &local).is_some());
        let other: Uri = "https://models.example.net/pack".parse().unwrap();
        assert!(through("proxy.example:3128", except, &other).is_some());
    }
}
