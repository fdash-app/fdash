//! The theme as a page needs it: the tokens by their names, read from the same file as the colours of the drawing.

use fdash_json::Json;
use gpui::{Rgba, rgb};

/// Tokens that are not colours, with what the web app has.
const FONTS: [(&str, &str); 2] = [
    ("--fd-font-sans", "\"Segoe UI\", system-ui, sans-serif"),
    ("--fd-font-mono", "Consolas, monospace"),
];
/// What a page is told (`FRAME_THEME_TOKENS` of web-core).
const COLORS: [&str; 14] = [
    "fg",
    "muted-fg",
    "surface",
    "list-bg",
    "header-bg",
    "border",
    "accent",
    "accent-fg",
    "danger",
    "danger-fg",
    "hover-bg",
    "selected-bg",
    "selected-fg",
    "notice-bg",
];
const SIZES: [&str; 6] = [
    "font-size",
    "space",
    "radius-sm",
    "radius-md",
    "control-height",
    "row-height",
];

#[derive(Debug, Clone)]
pub struct Look {
    pub is_dark: bool,
    pub background: [u8; 3],
    pub tokens: Vec<(String, String)>,
}

impl Look {
    pub fn of(is_dark: bool) -> Result<Self, String> {
        let json = Json::parse(include_str!("../../../../shared/theme.json"));
        let json = json.map_err(|error| error.to_string())?;
        let value = |part: &str, name: &str| {
            let part = json.as_object().and_then(|parts| parts.get(part));
            let value = part
                .and_then(Json::as_object)
                .and_then(|part| part.get(name));
            value.cloned().ok_or_else(|| format!("no token {name}"))
        };
        let part = if is_dark { "dark" } else { "light" };
        let mut tokens = Vec::new();
        for name in COLORS {
            let color = value(part, name)?;
            let color = color.as_text().ok_or("a colour is a text")?;
            tokens.push((format!("--fd-{name}"), color.to_string_lossy().into_owned()));
        }
        for name in SIZES {
            tokens.push((
                format!("--fd-{name}"),
                format!("{}px", value("sizes", name)?.to_text()),
            ));
        }
        tokens.extend(FONTS.map(|(name, value)| (name.to_owned(), value.to_owned())));
        let surface = tokens.iter().find(|(name, _)| name == "--fd-list-bg");
        let surface = surface.and_then(|(_, color)| Rgba::try_from(color.as_str()).ok());
        let surface = surface.ok_or("the background is no colour")?;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "from 0 to 255"
        )]
        let background = [surface.r, surface.g, surface.b].map(|part| (part * 255.0).round() as u8);
        Ok(Self {
            is_dark,
            background,
            tokens,
        })
    }

    pub fn background_text(&self) -> String {
        let [red, green, blue] = self.background;
        format!("#{red:02x}{green:02x}{blue:02x}")
    }

    pub fn background_color(&self) -> Rgba {
        let [red, green, blue] = self.background;
        rgb(u32::from_be_bytes([0, red, green, blue]))
    }

    /// The tokens in a page's address, so that it is styled before it first draws (`frameThemeFragment`).
    pub fn fragment(&self) -> String {
        let pairs: Vec<_> = self
            .tokens
            .iter()
            .map(|(name, value)| format!("{name}={}", encoded(value)))
            .collect();
        format!("#{}", pairs.join("&"))
    }
}

fn encoded(value: &str) -> String {
    value
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_') {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}
