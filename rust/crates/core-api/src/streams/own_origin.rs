//! The address of this server, as a Content-Security-Policy may name it.

/// The longest one taken: a host name has at most 253 characters.
const MAX_LENGTH: usize = 270;

/// The origin of this server as its pages see it: `https://files.example.com`, `http://nas.local:8080`. It stands in a
/// policy, and part of it may come from a header, so it holds a scheme, a host and a port and nothing else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnOrigin(String);

impl OwnOrigin {
    /// `None` for any other text, and for an IPv6 address, which a policy cannot name (CSP 3, `host-source`).
    pub fn new(text: &str) -> Option<Self> {
        let rest = text.strip_prefix("https://");
        let rest = rest.or_else(|| text.strip_prefix("http://"))?;
        let (host, port) = match rest.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (rest, None),
        };
        let is_host = !host.is_empty()
            && host
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_'));
        // `parse` alone would take a sign.
        let is_port = port.is_none_or(|port| {
            port.bytes().all(|byte| byte.is_ascii_digit())
                && port.parse::<u16>().is_ok_and(|port| port > 0)
        });
        (is_host && is_port && text.len() <= MAX_LENGTH).then(|| Self(text.to_owned()))
    }

    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::OwnOrigin;

    #[test]
    fn takes_a_scheme_a_host_and_a_port() {
        for text in [
            "https://files.example.com",
            "http://nas_1.local:8080",
            "http://10.0.0.2",
        ] {
            assert!(OwnOrigin::new(text).is_some(), "{text}");
        }
    }

    #[test]
    fn takes_nothing_that_would_say_more_in_a_policy() {
        let long = format!("http://{}", "a".repeat(300));
        for text in [
            "",
            "null",
            "http://",
            "http://*",
            "http://*.example.com",
            "http://a b",
            "http://a; script-src *",
            "http://a,b",
            "http://a\r\nx: y",
            "http://a 'unsafe-inline'",
            "http://a/path",
            "http://user@a",
            "http://a:",
            "http://a:*",
            "http://a:0",
            "http://a:+80",
            "http://a:80:80",
            "http://a:99999",
            "http://b\u{fc}cher.example",
            "http://[::1]:8080",
            "data:",
            "ftp://a",
            long.as_str(),
        ] {
            assert_eq!(OwnOrigin::new(text), None, "{text}");
        }
    }
}
