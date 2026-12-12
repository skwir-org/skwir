//! The proxy a request goes through, as the user set it: the variables
//! curl reads (`https_proxy`, `all_proxy`, `no_proxy`) where any is set,
//! else the system's settings, read again for each connection opened, as
//! they change with the network: on Linux the desktop's, resolved by its
//! portal (`ProxyResolver.Lookup`, which reads GNOME's or KDE's settings
//! and a configuration script), on macOS and Windows the system's
//! (hyper-util's reading of them: macOS's dynamic store, Windows' Internet
//! settings; neither's configuration script). An HTTP proxy carries a
//! connection in a `CONNECT` tunnel; a SOCKS proxy (4, 4a, 5, 5h) carries
//! it too. A proxy reached in TLS (`https://`) is not one Skwir speaks to,
//! and says so.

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
#[cfg(any(target_os = "macos", windows))]
fn system(dst: &Uri) -> Route {
    Matcher::from_system()
        .intercept(dst)
        .map_or(Route::Direct, Route::Through)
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
/// and libproxy's `socks://` is SOCKS 5, names resolved by the proxy.
#[cfg(any(target_os = "linux", test))]
fn first_usable(proxies: &[String], dst: &Uri) -> Route {
    for proxy in proxies {
        if proxy.starts_with("direct://") {
            return Route::Direct;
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
    }
}
