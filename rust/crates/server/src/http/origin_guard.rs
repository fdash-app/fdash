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

    /// The address of this server for the policy of a plugin page: the origin of `publicUrl` or, without one, the
    /// `Host` of the request for that page, the same two that the Origin check trusts. A browser sends as `Host` where it
    /// really asks, so a page can never be told another server; who forges the header only gets an odd page himself.
    /// The scheme is not known then: in a policy `http:` also means `https:`, and a page of `https:` may load nothing
    /// over `http:` anyway.
    pub(crate) fn own_origin(&self, request: &RequestMeta) -> Option<OwnOrigin> {
        match &self.public_origin {
            Some(origin) => OwnOrigin::new(origin),
            None => OwnOrigin::new(&format!("http://{}", joined(request, "host")?)),
        }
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
        let host = request.values("host").next();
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

    #[test]
    fn its_own_address_is_the_public_url_or_the_host_of_the_request() {
        let own =
            |public_url, headers: &[_]| OriginGuard::new(public_url).own_origin(&request(headers));
        let forged = ("host", "evil.example");
        let public = own(Some("https://files.example.org/fdash"), &[forged]);
        assert_eq!(public, OwnOrigin::new("https://files.example.org"));
        let host = own(None, &[("host", "files.local:8080")]);
        assert_eq!(host, OwnOrigin::new("http://files.local:8080"));
        for headers in [
            &[][..],
            &[HOST, HOST],
            &[("host", "a; script-src *")],
            &[("host", "[::1]:8080")],
        ] {
            assert_eq!(own(None, headers), None, "{headers:?}");
        }
        let proxy = [HOST, ("x-forwarded-host", "evil.example")];
        assert_eq!(own(None, &proxy), OwnOrigin::new("http://files.local"));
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
