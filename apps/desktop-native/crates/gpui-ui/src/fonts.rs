//! The fonts by name. On Linux GPUI knows neither the usual words for them (`monospace`) nor the choice of the system:
//! an unknown name gives the font of the window, so the first known one that is installed is taken.

use gpui::{Font, SharedString, TextSystem, px};

const TEXT: [&str; 5] = [
    "Segoe UI",
    "Noto Sans",
    "Ubuntu",
    "Cantarell",
    "DejaVu Sans",
];

const FIXED: [&str; 9] = [
    "Consolas",
    "DejaVu Sans Mono",
    "Noto Sans Mono",
    "Liberation Mono",
    "Ubuntu Mono",
    "Ubuntu Sans Mono",
    "Adwaita Mono",
    "Source Code Pro",
    "FreeMono",
];

/// The font of the window. The one GPUI takes by itself on Linux has only one weight.
pub fn ui_font(installed: &[String]) -> SharedString {
    known(&TEXT, installed).unwrap_or(".SystemUIFont").into()
}

/// The font of a text whose columns stand below each other.
pub fn fixed_font(system: &TextSystem) -> Font {
    let is_fixed = |name: &str| {
        let font = system.resolve_font(&gpui::font(name.to_owned()));
        let width = |character| system.advance(font, px(100.0), character).ok();
        let (narrow, wide) = (width('i'), width('m'));
        narrow.is_some() && narrow == wide
    };
    gpui::font(fixed_name(&system.all_font_names(), is_fixed).to_owned())
}

fn fixed_name(installed: &[String], is_fixed: impl Fn(&str) -> bool) -> &str {
    let other = || {
        let mut names = installed.iter().map(String::as_str);
        names.find(|name| name.contains("Mono") && is_fixed(name))
    };
    // Without any the columns keep their width, and the letters of another font stand in them.
    known(&FIXED, installed).or_else(other).unwrap_or(FIXED[0])
}

fn known(names: &[&'static str], installed: &[String]) -> Option<&'static str> {
    let mut names = names.iter().copied();
    names.find(|name| installed.iter().any(|font| font == name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn takes_the_first_known_font_that_is_installed() {
        let fonts = installed(&["DejaVu Sans", "DejaVu Sans Mono", "FreeMono", "Noto Sans"]);
        assert_eq!(ui_font(&fonts), "Noto Sans");
        assert_eq!(fixed_name(&fonts, |_| true), "DejaVu Sans Mono");
        assert_eq!(ui_font(&[]), ".SystemUIFont");
    }

    #[test]
    fn takes_an_unknown_fixed_font_only_when_its_letters_are_equally_wide() {
        let fonts = installed(&["Monotype Script", "Some Mono", "Zeta"]);
        assert_eq!(fixed_name(&fonts, |name| name == "Some Mono"), "Some Mono");
        assert_eq!(fixed_name(&fonts, |_| false), "Consolas");
    }
}
