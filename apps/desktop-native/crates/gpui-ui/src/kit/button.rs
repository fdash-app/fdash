//! Buttons. A caller adds what a press does.

use gpui::{
    Div, ElementId, FontWeight, InteractiveElement as _, ParentElement as _, Role, SharedString,
    Stateful, StatefulInteractiveElement as _, Styled as _, div,
};

use crate::kit::icon;
use crate::theme::Theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonLook {
    Plain,
    Primary,
    Danger,
}

/// A button with a visible text.
pub fn button(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    look: ButtonLook,
    is_focused: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let colors = theme.colors;
    let (bg, fg, border) = match look {
        ButtonLook::Plain => (colors.surface, colors.fg, colors.control_border),
        ButtonLook::Primary => (colors.accent, colors.accent_fg, colors.accent),
        ButtonLook::Danger => (colors.danger, colors.danger_fg, colors.danger),
    };
    let text = text.into();
    let ring = if is_focused {
        colors.focus_ring
    } else {
        gpui::transparent_black()
    };
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(text.clone())
        // The ring stands off the button, as an outline does.
        .p(gpui::px(1.0))
        .border_2()
        .border_color(ring)
        .rounded(theme.sizes.radius_lg)
        .child(
            div()
                .h(theme.sizes.control)
                .px_3()
                .flex()
                .items_center()
                .rounded(theme.sizes.radius_md)
                .border_1()
                .border_color(border)
                .bg(bg)
                .text_color(fg)
                .font_weight(if look == ButtonLook::Plain {
                    FontWeight::NORMAL
                } else {
                    FontWeight::MEDIUM
                })
                .hover(|style| style.opacity(0.9))
                .child(text),
        )
}

/// A small icon button inside a larger element, such as a tab's X.
pub fn embedded_button(
    id: impl Into<ElementId>,
    icon_name: &str,
    label: impl Into<SharedString>,
    theme: &Theme,
) -> Stateful<Div> {
    let colors = theme.colors;
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .flex_none()
        .size(theme.sizes.embedded)
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme.sizes.radius_sm)
        .hover(move |style| style.bg(colors.hover_bg))
        .active(move |style| style.bg(colors.pressed_bg))
        .child(icon(icon_name, theme.sizes.inline_icon, colors.muted_fg))
}

/// A small button of a line of tools; one that is on is pressed in.
pub fn tool_button(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    label: impl Into<SharedString>,
    is_on: bool,
    theme: &Theme,
) -> Stateful<Div> {
    let Theme { colors, sizes } = *theme;
    let (bg, border) = if is_on {
        (colors.accent_tint, colors.accent)
    } else {
        (gpui::transparent_black(), gpui::transparent_black())
    };
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .aria_toggled(is_on.into())
        .flex_none()
        .px_1p5()
        .rounded(sizes.radius_sm)
        .border_1()
        .border_color(border)
        .bg(bg)
        .hover(move |style| style.bg(colors.hover_bg))
        .active(move |style| style.bg(colors.pressed_bg))
        .child(text.into())
}

/// The line above a file that holds its tools.
pub fn tool_line(theme: &Theme) -> Div {
    let colors = theme.colors;
    div()
        .flex_none()
        .px_2()
        .py_px()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x_2()
        .bg(colors.surface)
        .border_b_1()
        .border_color(colors.border)
}
