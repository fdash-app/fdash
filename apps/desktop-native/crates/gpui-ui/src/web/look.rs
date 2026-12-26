//! The theme as pages need it: tokens by their names, from the same file as the colours of the drawing.

use fdash_app_model::page::PAGE_TOKENS;
use fdash_json::Json;
use gpui::{Hsla, Rgba};

#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub is_dark: bool,
    /// What is seen until a page draws: that of the lists, so that opening one does not flash.
    pub background: [u8; 3],
    pub tokens: Vec<(String, String)>,
}

impl Look {
    /// `text_font` and `fixed_font` are those of the app.
    pub fn of(is_dark: bool, background: Hsla, text_font: &str, fixed_font: &str) -> Self {
        let json = Json::parse(include_str!("../../../../shared/theme.json")).ok();
        let value = |part: &str, name: &str| {
            let part = json.as_ref()?.as_object()?.get(part)?;
            part.as_object()?.get(name)
        };
        let part = if is_dark { "dark" } else { "light" };
        let token = |full: &str| {
            let name = full.strip_prefix("--fd-")?;
            match name {
                "font-sans" => return Some(format!("\"{text_font}\", system-ui, sans-serif")),
                "font-mono" => return Some(format!("\"{fixed_font}\", monospace")),
                _ => {}
            }
            let color = value(part, name).and_then(Json::as_text);
            let color = color.map(|color| color.to_string_lossy().into_owned());
            color.or_else(|| value("sizes", name).map(|size| format!("{}px", size.to_text())))
        };
        let tokens = PAGE_TOKENS.iter();
        let tokens = tokens.filter_map(|name| Some(((*name).to_owned(), token(name)?)));
        Self {
            is_dark,
            background: bytes_of(background.into()),
            tokens: tokens.collect(),
        }
    }

    /// The background as CSS has it.
    pub fn background_text(&self) -> String {
        let [red, green, blue] = self.background;
        format!("#{red:02x}{green:02x}{blue:02x}")
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "from 0 to 255"
)]
fn bytes_of(color: Rgba) -> [u8; 3] {
    [color.r, color.g, color.b].map(|part| (part * 255.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Themes;

    #[test]
    fn a_page_gets_every_token_in_both_themes() {
        let themes = Themes::shared().unwrap();
        for (is_dark, theme) in [(false, themes.light), (true, themes.dark)] {
            let look = Look::of(is_dark, theme.colors.list_bg, "Segoe UI", "Consolas");
            let names: Vec<_> = look.tokens.iter().map(|(name, _)| name.as_str()).collect();
            assert_eq!(names, PAGE_TOKENS);
            let value = |name: &str| {
                let mut tokens = look.tokens.iter();
                tokens.find(|token| token.0 == name).unwrap().1.clone()
            };
            assert_eq!(
                value("--fd-list-bg"),
                format!("{}ff", look.background_text())
            );
            assert!(value("--fd-row-height").ends_with("px"));
            assert_eq!(value("--fd-font-mono"), "\"Consolas\", monospace");
        }
    }
}
