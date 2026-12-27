//! Colours and sizes, from the tokens of the web app (`shared/theme.json`, written from
//! `packages/ui-kit/src/theme.css`). A drawing names a token by its role and never a colour.

use fdash_json::Json;
use gpui::{Hsla, Pixels, Rgba, px};

macro_rules! tokens {
    ($name:ident: $value:ty, $read:path, { $($field:ident = $token:literal),* $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub struct $name {
            $(pub $field: $value),*
        }

        impl $name {
            fn read(json: &Json, part: &str) -> Result<Self, String> {
                let tokens = json.as_object().and_then(|parts| parts.get(part));
                let token = |name: &str| {
                    let value = tokens.and_then(Json::as_object).and_then(|tokens| tokens.get(name));
                    let value = value.and_then($read);
                    value.ok_or_else(|| format!("{part} has no token {name}"))
                };
                Ok(Self { $($field: token($token)?),* })
            }
        }
    };
}

tokens!(Colors: Hsla, color, {
    fg = "fg",
    muted_fg = "muted-fg",
    border = "border",
    control_border = "control-border",
    accent = "accent",
    accent_fg = "accent-fg",
    accent_tint = "accent-tint",
    folder_fill = "folder-icon-fill",
    selected_mark = "selected-mark",
    focus_ring = "focus-ring",
    danger = "danger",
    danger_fg = "danger-fg",
    backdrop = "backdrop",
    surface = "surface",
    hover_bg = "hover-bg",
    pressed_bg = "pressed-bg",
    header_bg = "header-bg",
    tabs_bg = "tabs-bg",
    tab_active_bg = "tab-active-bg",
    tab_current_bg = "tab-current-bg",
    tab_border = "tab-border",
    tab_separator = "tab-separator",
    tab_accent = "tab-accent",
    pathbar_bg = "pathbar-bg",
    pathbar_active_bg = "pathbar-active-bg",
    columns_bg = "columns-bg",
    columns_hover_bg = "columns-hover-bg",
    columns_sort_fg = "columns-sort-fg",
    list_bg = "list-bg",
    statusbar_bg = "statusbar-bg",
    selected_fg = "selected-fg",
    selected_bg = "selected-bg",
    hidden_fg = "hidden-fg",
    hidden_muted_fg = "hidden-muted-fg",
    cursor_bg = "cursor-bg",
    cursor_outline = "cursor-outline",
    cursor_inactive_bg = "cursor-inactive-bg",
    cursor_inactive_outline = "cursor-inactive-outline",
    drop_bg = "drop-bg",
    drop_outline = "drop-outline",
    job_chip_bg = "job-chip-bg",
    job_chip_border = "job-chip-border",
    job_waiting_bg = "job-waiting-bg",
    job_progress_bg = "job-progress-bg",
    job_failed_bg = "job-failed-bg",
    job_failed_border = "job-failed-border",
    job_partial_bg = "job-partial-bg",
    job_partial_fg = "job-partial-fg",
});

tokens!(Sizes: Pixels, pixels, {
    font = "font-size",
    radius_sm = "radius-sm",
    radius_md = "radius-md",
    radius_lg = "radius-lg",
    control = "control-height",
    text_area = "text-area-height",
    row = "row-height",
    icon = "icon-size",
    inline_icon = "inline-icon-size",
    app_icon = "app-icon-size",
    meta = "meta-size",
    app_menu = "app-menu-width",
    tab_min = "tab-min-width",
    tab_max = "tab-max-width",
    tab_accent = "tab-accent-width",
    embedded = "embedded-size",
    panel_min = "panel-min-width",
    chip = "job-chip-height",
    chip_min = "job-chip-min",
    chip_max = "job-chip-max",
});

/// The colours of one appearance with the sizes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    pub colors: Colors,
    pub sizes: Sizes,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Themes {
    pub light: Theme,
    pub dark: Theme,
}

impl Themes {
    pub fn read(text: &str) -> Result<Self, String> {
        let json = Json::parse(text).map_err(|error| error.to_string())?;
        let sizes = Sizes::read(&json, "sizes")?;
        let theme = |part| {
            Ok::<_, String>(Theme {
                colors: Colors::read(&json, part)?,
                sizes,
            })
        };
        Ok(Self {
            light: theme("light")?,
            dark: theme("dark")?,
        })
    }

    pub fn of(&self, is_dark: bool) -> Theme {
        if is_dark { self.dark } else { self.light }
    }

    /// The themes of the web app.
    pub fn shared() -> Result<Self, String> {
        Self::read(include_str!("../../../shared/theme.json"))
    }
}

fn color(json: &Json) -> Option<Hsla> {
    let text = json.as_text()?.to_string_lossy();
    Some(Rgba::try_from(&*text).ok()?.into())
}

#[expect(clippy::cast_possible_truncation, reason = "GPUI measures in f32")]
fn pixels(json: &Json) -> Option<Pixels> {
    json.as_number().map(|number| px(number as f32))
}

#[cfg(test)]
mod tests {
    use super::Themes;

    #[test]
    fn every_token_is_in_the_shared_theme() {
        let themes = Themes::shared().unwrap();
        assert_ne!(themes.light.colors, themes.dark.colors);
        assert_eq!(themes.light.sizes, themes.dark.sizes);
    }
}
