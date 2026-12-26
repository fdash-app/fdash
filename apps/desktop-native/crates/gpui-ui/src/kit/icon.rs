//! One of the shared icons, in one colour.

use gpui::{Hsla, IntoElement, Pixels, Styled as _, svg};

pub fn icon(name: &str, size: Pixels, color: Hsla) -> impl IntoElement + use<> {
    svg()
        .path(format!("{name}.svg"))
        .size(size)
        .flex_none()
        .text_color(color)
}
