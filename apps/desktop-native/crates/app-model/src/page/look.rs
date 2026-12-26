//! The app's look as a page gets it.

use fdash_json::WireText;

/// The one origin a page's files come from: the browser asks the app for them, nothing goes over a network. WebView2 lets
/// no page without an origin fetch from a scheme of ours, and WebKit asks the app for nothing but such schemes.
#[cfg(not(target_os = "linux"))]
pub const PAGE_ORIGIN: &str = "https://fdash.localhost";
#[cfg(not(target_os = "linux"))]
pub const PAGE_API: &str = "https://fdash.localhost/api/v1";
#[cfg(target_os = "linux")]
pub const PAGE_ORIGIN: &str = "fdash://app";
#[cfg(target_os = "linux")]
pub const PAGE_API: &str = "fdash://app/api/v1";

/// The tokens of the theme a page is given (web-core's `FRAME_THEME_TOKENS`).
pub const PAGE_TOKENS: [&str; 22] = [
    "--fd-fg",
    "--fd-muted-fg",
    "--fd-surface",
    "--fd-list-bg",
    "--fd-header-bg",
    "--fd-border",
    "--fd-accent",
    "--fd-accent-fg",
    "--fd-danger",
    "--fd-danger-fg",
    "--fd-hover-bg",
    "--fd-selected-bg",
    "--fd-selected-fg",
    "--fd-notice-bg",
    "--fd-font-sans",
    "--fd-font-mono",
    "--fd-font-size",
    "--fd-space",
    "--fd-radius-sm",
    "--fd-radius-md",
    "--fd-control-height",
    "--fd-row-height",
];

const MAX_VALUE_LENGTH: usize = 200;

/// The theme in the fragment of the page's address, so that it is styled from its first picture. Values a page would
/// refuse are left out.
pub fn theme_fragment<'a>(theme: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    let pairs: Vec<String> = theme
        .into_iter()
        .filter(|(name, value)| is_token(name) && value.encode_utf16().count() <= MAX_VALUE_LENGTH)
        .map(|(name, value)| format!("{}={}", encoded(name), encoded(value)))
        .collect();
    if pairs.is_empty() {
        String::new()
    } else {
        format!("#{}", pairs.join("&"))
    }
}

fn is_token(name: &str) -> bool {
    let is_part = |byte: u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-';
    name.strip_prefix("--fd-")
        .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(is_part))
}

/// As `encodeURIComponent` writes it.
pub(crate) fn encoded(text: &str) -> String {
    use std::fmt::Write as _;
    let mut written = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            written.push(char::from(byte));
        } else {
            let _ = write!(written, "%{byte:02X}");
        }
    }
    written
}

/// The theme as the messages carry it.
pub(super) fn theme_of(theme: &[(String, String)]) -> fdash_contracts::FrameTheme {
    theme
        .iter()
        .map(|(name, value)| {
            (
                WireText::from(name.as_str()),
                WireText::from(value.as_str()),
            )
        })
        .collect()
}
