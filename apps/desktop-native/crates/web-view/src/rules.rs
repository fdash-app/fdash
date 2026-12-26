//! What pages may do and how answers are written, decided apart from the calls of the system.

/// Whether a URL is of the app's origin (`https://fdash.localhost`), not of one that only begins like it.
pub(crate) fn is_of_origin(origin: &str, url: &str) -> bool {
    url.strip_prefix(origin)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// Whether a window or a frame may load a URL.
pub(crate) fn may_load(origin: &str, url: &str) -> bool {
    // The browser's PDF viewer makes itself a frame out of an empty one.
    is_of_origin(origin, url) || url == "about:blank"
}

/// Headers as the browser takes them. A header with a line break would be two, so it is left out.
pub(crate) fn header_lines(headers: &[(String, String)]) -> String {
    let headers = headers.iter();
    let headers =
        headers.filter(|(name, value)| !format!("{name}{value}").contains(['\r', '\n', '\0']));
    let lines: Vec<_> = headers
        .map(|(name, value)| format!("{name}: {value}"))
        .collect();
    lines.join("\r\n")
}

/// A colour as Windows keeps it: blue, green, red from the highest byte.
pub(crate) fn color_number([red, green, blue]: [u8; 3]) -> u32 {
    u32::from_le_bytes([red, green, blue, 0])
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGIN: &str = "https://fdash.localhost";

    #[test]
    fn loads_only_pages_of_the_origin() {
        assert!(may_load(ORIGIN, "https://fdash.localhost/native/page"));
        assert!(may_load(ORIGIN, "about:blank"));
        for url in [
            "https://fdash.localhost",
            "https://fdash.localhost.example.com/",
            "https://fdash.localhost:8443/",
            "https://fdash.localhost@example.com/",
            "http://fdash.localhost/",
            "https://example.com/?https://fdash.localhost/",
            "file:///C:/secret.txt",
            "about:blank#x",
            "data:text/html,x",
            "",
        ] {
            assert!(!may_load(ORIGIN, url), "{url}");
        }
    }

    #[test]
    fn answers_no_request_for_an_empty_page() {
        assert!(!is_of_origin(ORIGIN, "about:blank"));
        assert!(is_of_origin(
            ORIGIN,
            "https://fdash.localhost/api/v1/health"
        ));
    }

    #[test]
    fn leaves_out_a_header_that_would_be_two() {
        let header = |name: &str, value: &str| (name.to_owned(), value.to_owned());
        let headers = [
            header("content-type", "text/html"),
            header("x-name", "a\r\nset-cookie: b"),
            header("x\nname", "a"),
            header("content-range", "bytes 0-1/2"),
        ];
        assert_eq!(
            header_lines(&headers),
            "content-type: text/html\r\ncontent-range: bytes 0-1/2"
        );
        assert_eq!(header_lines(&[]), "");
    }

    #[test]
    fn writes_a_color_as_windows_does() {
        assert_eq!(color_number([0x11, 0x22, 0x33]), 0x0033_2211);
    }
}
