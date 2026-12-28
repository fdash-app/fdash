//! Words that options take, and how they stand on the wire.
use serde_json::Value;

use crate::screen::wire::object;

macro_rules! words {
    ($($(#[$doc:meta])* $name:ident { $($(#[$word_doc:meta])* $word:ident = $told:literal),+ $(,)? })+) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($(#[$word_doc])* $word,)+
        }

        impl From<$name> for Value {
            fn from(word: $name) -> Self {
                match word {
                    $($name::$word => $told.into(),)+
                }
            }
        }
    )+};
}

words! {
    /// What something means. fdash gives each a sign of its own beside the colour.
    Tone {
        Info = "info",
        Success = "success",
        Warning = "warning",
        Error = "error",
        /// It needs nobody.
        Quiet = "quiet",
    }
    /// Whether an action in a [`Menu`](super::Menu) is seen. Without it, while there is room, and the last ones go behind the three dots
    /// first. It means nothing outside of a menu.
    Show {
        /// It is always seen.
        Always = "always",
        /// It stands only behind the three dots.
        Never = "never",
    }
    /// What the sign of an action means. fdash draws it.
    Icon {
        Search = "search",
        GoTo = "goTo",
        Previous = "previous",
        Next = "next",
        Add = "add",
        Edit = "edit",
        Delete = "delete",
        Save = "save",
        Refresh = "refresh",
        Undo = "undo",
        Redo = "redo",
        Copy = "copy",
        Download = "download",
        Settings = "settings",
        Info = "info",
    }
    /// What a text field is for.
    FieldKind {
        /// Templates and patterns.
        Code = "code",
        /// A filter.
        Search = "search",
    }
    /// Whether a section is folded. Without it the user cannot fold it.
    Collapsed {
        Yes = "yes",
        No = "no",
        /// Only where there is little room.
        Auto = "auto",
    }
    /// The room for pictures, kept while one loads and where there is none.
    PictureShape {
        Portrait = "portrait",
        Square = "square",
        Landscape = "landscape",
    }
    /// How large an image is.
    ImageSize {
        /// As high as a line of text, for a logo beside words.
        Line = "line",
        Small = "small",
        Large = "large",
    }
}

/// A picture that the plugin has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture(Value);

impl Picture {
    /// From the plugin's folder `assets/`.
    pub fn asset(path: &str) -> Self {
        Self(object(vec![("from", "asset".into()), ("path", path.into())]).into())
    }

    /// One in that folder for each theme, such as a logo in dark and in light letters.
    pub fn assets(light: &str, dark: &str) -> Self {
        let says = vec![
            ("from", "asset".into()),
            ("path", light.into()),
            ("dark", dark.into()),
        ];
        Self(object(says).into())
    }

    /// One that a task stored for the user under `key`, as a `data:` URL of pixels (PNG, JPEG, WebP, ...), never SVG.
    pub fn stored(key: &str) -> Self {
        Self(object(vec![("from", "kv".into()), ("key", key.into())]).into())
    }
}

impl From<Picture> for Value {
    fn from(picture: Picture) -> Self {
        picture.0
    }
}

/// As JavaScript writes it: a whole number has no point.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a whole number of this size fits"
)]
pub(crate) fn number(value: f64) -> Value {
    const MOST: f64 = 9_007_199_254_740_991.0;
    match value.fract() == 0.0 && value.abs() <= MOST {
        true => (value as i64).into(),
        false => value.into(),
    }
}
