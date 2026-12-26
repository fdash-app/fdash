//! The CSRF and Origin rules for changing requests.

use fdash_application::ports::RequestMeta;
use fdash_contracts::{CSRF_HEADER, CSRF_HEADER_VALUE};
use fdash_core_api::OwnOrigin;
use fdash_domain::{DomainError, DomainErrorCode};
use fdash_json::Json;
use url::Url;

/// CSRF protection for changing requests (brief 12). The browser sends the proxy's session cookie
/// automatically, so such a request must carry `X-Fdash: 1` (a custom header forces a CORS preflight for
/// cross-site requests) and, when it has an `Origin`, that origin must match the origin of `publicUrl`
/// or, without one, the request's `Host`.
#[derive(Debug)]
pub(crate) struct OriginGuard {
    /// The origin of `server.publicUrl`.
    public_origin: Option<String>,
}

impl OriginGuard {
    /// `public_url` as the configuration has it, which has checked that it is a URL. No origin equals
    /// one that is none.
    pub(crate) fn new(public_url: Option<&str>) -> Self {
        let public_origin = public_url.map(|text| match Url::parse(text) {
            Ok(url) => url.origin().ascii_serialization(),
            Err(_) => text.to_owned(),
        });
        Self { public_origin }
    }

    /// The address of this server as the browser sees it, for the policy of a plugin page: the origin of `publicUrl` or,
    /// without one, that of the `Referer` when it is at the `Host` of the request. The app that frames the page is the
    /// referrer. `Host` alone would not do: behind a proxy that rewrites it it names an address of the proxy's side, such
    /// as `127.0.0.1:3000`, which in the browser is another computer. Nothing is named when the two differ or one is
    /// missing.
    pub(crate) fn own_origin(&self, request: &RequestMeta) -> Option<OwnOrigin> {
        if let Some(origin) = &self.public_origin {
            return OwnOrigin::new(origin);
        }
        let referrer = Url::parse(sole(request, "referer")?).ok()?;
        let is_here = host_of(&referrer) == sole_host(request)?;
        let origin = is_here.then(|| referrer.origin().ascii_serialization())?;
        OwnOrigin::new(&origin)
    }

    /// Whether a changing request may go on.
    pub(crate) fn check_change(&self, request: &RequestMeta) -> Result<(), DomainError> {
        if joined(request, CSRF_HEADER).as_deref() != Some(CSRF_HEADER_VALUE) {
            return Err(denied(&format!("Missing {CSRF_HEADER} header")));
        }
        self.check_origin(request)
    }

    /// The Origin check alone, also used for WebSocket upgrades.
    pub(crate) fn check_origin(&self, request: &RequestMeta) -> Result<(), DomainError> {
        // Browsers always send Origin on cross-site requests; other clients cannot ride on cookies.
        let Some(origin) = joined(request, "origin") else {
            return Ok(());
        };
        let Ok(url) = Url::parse(&origin) else {
            let error = denied("Malformed Origin header");
            return Err(error.with_details([("origin", origin.into())]));
        };
        // With `publicUrl` the full origin (scheme, host, port) must match. Without it only the host can
        // be compared: behind a TLS-terminating proxy the server does not know the browser's scheme.
        let host = sole_host(request);
        let (expected, matches, hint) = match &self.public_origin {
            Some(expected) => {
                let matches = url.origin().ascii_serialization() == *expected;
                (Some(expected.as_str()), matches, None)
            }
            None => (host, Some(host_of(&url).as_str()) == host, Some(HINT)),
        };
        if matches {
            return Ok(());
        }
        let text = |text: Option<&str>| text.map_or(Json::Null, Json::from);
        Err(denied("Origin does not match this server").with_details([
            ("origin", origin.into()),
            ("expected", text(expected)),
            ("hint", text(hint)),
        ]))
    }
}

const HINT: &str = "Set server.publicUrl (FDASH_PUBLIC_URL) if a proxy rewrites Host";

fn denied(message: &str) -> DomainError {
    DomainError::new(DomainErrorCode::PermissionDenied, message)
}

/// The header `name`; one that came several times is joined, so it equals no single value.
fn joined(request: &RequestMeta, name: &str) -> Option<String> {
    let values: Vec<_> = request.values(name).collect();
    (!values.is_empty()).then(|| values.join(", "))
}

/// The `Host` of a request. It is compared as it is with the host of a URL, so one in capitals equals none; browsers
/// send it in small letters.
fn sole_host(request: &RequestMeta) -> Option<&str> {
    sole(request, "host")
}

/// The header `name`, when it came once.
fn sole<'a>(request: &'a RequestMeta, name: &'a str) -> Option<&'a str> {
    let mut values = request.values(name);
    let value = values.next();
    value.filter(|_| values.next().is_none())
}

/// `URL.host`: with the port unless it is the scheme's own.
fn host_of(url: &Url) -> String {
    let host = url.host_str().unwrap_or_default();
    match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use fdash_application::ports::RequestMeta;

    use super::{OriginGuard, OwnOrigin};

    fn request(headers: &[(&str, &str)]) -> RequestMeta {
        let headers = headers.iter();
        let headers = headers.map(|(name, value)| ((*name).to_owned(), (*value).to_owned()));
        RequestMeta {
            headers: headers.collect(),
            remote_address: None,
        }
    }

    /// Whether a request with these headers may change something.
    fn allows(public_url: Option<&str>, headers: &[(&str, &str)]) -> bool {
        let guard = OriginGuard::new(public_url);
        guard.check_change(&request(headers)).is_ok()
    }

    const CSRF: (&str, &str) = ("x-fdash", "1");
    const HOST: (&str, &str) = ("host", "files.local");

    /// The address named for a page that was asked for with these headers.
    fn named(public_url: Option<&str>, headers: &[(&str, &str)]) -> Option<OwnOrigin> {
        OriginGuard::new(public_url).own_origin(&request(headers))
    }

    #[test]
    fn its_own_address_is_the_public_url_whatever_the_request_says() {
        let forged = [
            ("host", "evil.example"),
            ("referer", "http://evil.example/"),
        ];
        for headers in [&[][..], &[HOST], &forged] {
            let origin = named(Some("https://files.example.org/fdash"), headers);
            assert_eq!(origin, OwnOrigin::new("https://files.example.org"));
        }
    }

    #[test]
    fn without_a_public_url_it_is_that_of_the_app_that_frames_the_page() {
        for (host, referrer, origin) in [
            ("files.local", "https://files.local/", "https://files.local"),
            (
                "files.local",
                "http://files.local:80/window.html?a=b",
                "http://files.local",
            ),
            (
                "files.local:8443",
                "https://files.local:8443/",
                "https://files.local:8443",
            ),
            (
                "10.0.0.2:3000",
                "http://10.0.0.2:3000/",
                "http://10.0.0.2:3000",
            ),
        ] {
            let origin = OwnOrigin::new(origin);
            assert!(origin.is_some());
            assert_eq!(
                named(None, &[("host", host), ("referer", referrer)]),
                origin
            );
        }
    }

    #[test]
    fn it_is_not_named_when_the_app_is_elsewhere_or_not_known() {
        // A proxy that rewrites the host, another port, another site, and what is no address of a server.
        for (host, referrer) in [
            ("127.0.0.1:3000", "https://files.example.org/"),
            ("files.local", "http://files.local:8080/"),
            ("files.local", "https://evil.example/files.local"),
            ("files.local", "https://files.local@evil.example/"),
            ("files.local", "about:blank"),
            ("files.local", "files.local"),
            ("files.local", "ftp://files.local/"),
            ("files.local", ""),
            ("[::1]:3000", "http://[::1]:3000/"),
            ("a; script-src *", "http://a; script-src */"),
        ] {
            let origin = named(None, &[("host", host), ("referer", referrer)]);
            assert_eq!(origin, None, "{host} {referrer}");
        }
        let app = ("referer", "http://files.local/");
        for headers in [
            &[][..],
            &[HOST],
            &[app],
            &[HOST, app, app],
            &[app, ("x-forwarded-host", "files.local")],
        ] {
            assert_eq!(named(None, headers), None, "{headers:?}");
        }
    }

    #[test]
    fn the_host_is_read_alike_for_a_page_and_for_a_change() {
        let app = ("referer", "http://files.local/");
        let origin = ("origin", "http://files.local");
        let both = |hosts: &[(&'static str, &'static str)]| {
            let page = [hosts, &[app]].concat();
            let change = [hosts, &[CSRF, origin]].concat();
            (named(None, &page).is_some(), allows(None, &change))
        };
        assert_eq!(both(&[HOST]), (true, true));
        assert_eq!(both(&[HOST, HOST]), (false, false));
        assert_eq!(both(&[HOST, ("host", "evil.example")]), (false, false));
        assert_eq!(both(&[("host", "Files.Local")]), (false, false));
        assert_eq!(both(&[]), (false, false));
    }

    #[test]
    fn a_change_needs_the_header_once() {
        assert!(allows(None, &[HOST, CSRF]));
        for headers in [&[HOST][..], &[HOST, ("x-fdash", "2")], &[HOST, CSRF, CSRF]] {
            assert!(!allows(None, headers), "{headers:?}");
        }
    }

    #[test]
    fn without_a_public_url_the_host_must_match_whatever_the_scheme() {
        let from = |origin| allows(None, &[HOST, CSRF, ("origin", origin)]);
        for origin in [
            "https://files.local",
            "http://files.local:80",
            "HTTPS://Files.Local",
        ] {
            assert!(from(origin), "{origin}");
        }
        for origin in [
            "https://files.local:8443",
            "https://evil.example",
            "null",
            "not a url",
            "file://",
        ] {
            assert!(!from(origin), "{origin}");
        }
        assert!(!allows(None, &[CSRF, ("origin", "https://files.local")]));
        let same = ("origin", "https://files.local");
        assert!(!allows(None, &[HOST, CSRF, same, same]));
    }

    #[test]
    fn a_public_url_must_match_with_scheme_and_port_whatever_the_host() {
        let from = |origin| {
            let public_url = Some("https://files.example.org/fdash");
            allows(public_url, &[HOST, CSRF, ("origin", origin)])
        };
        assert!(from("https://files.example.org"));
        assert!(from("https://files.example.org:443"));
        assert!(!from("https://files.local"));
        assert!(!from("http://files.example.org"));
    }
}
