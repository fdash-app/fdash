//! The title bar: the app's menu, the tabs of both panels, and the buttons of the window.

use fdash_app_model::view::TabView;
use fdash_app_model::{Event, PointerButton, Side};
use gpui::{
    App, ClickEvent, Context, Decorations, FontWeight, InteractiveElement as _, IntoElement,
    MouseButton, MouseDownEvent, ParentElement as _, Pixels, Role, StatefulInteractiveElement as _,
    Styled as _, Window, WindowControlArea, div, img, prelude::FluentBuilder as _, px,
};

use super::Root;
use super::split::Halves;
use crate::kit::{embedded_button, icon};
use crate::theme::Theme;

pub const HEIGHT: Pixels = px(36.0);

/// Whether the window's buttons are ours to draw. On Linux the window manager may refuse our wish to draw them, as sway
/// does for a tiled window and GPUI itself on X11 without a compositor: there is a title bar above ours then.
const fn are_buttons_ours(decorations: Decorations) -> bool {
    cfg!(windows) || matches!(decorations, Decorations::Client { .. })
}

pub fn header(
    root: &Root,
    halves: Halves,
    decorations: Decorations,
    theme: &Theme,
    cx: &Context<Root>,
) -> impl IntoElement + use<> {
    let Theme { colors, sizes } = *theme;
    let has_buttons = are_buttons_ours(decorations);
    let half = |side: Side| {
        halves
            .place(side)
            .h_full()
            .flex()
            .items_end()
            .when(side == Side::Left, |half| {
                half.child(app_menu(root, theme, cx))
            })
            .when(side == Side::Right, |half| {
                half.border_l_1().border_color(colors.tab_border)
            })
            .child(tabs(root, side, theme, cx))
            .child(drag_area())
            .when(side == Side::Right && has_buttons, |half| {
                half.child(window_buttons(theme))
            })
    };
    div()
        .flex_none()
        .h(HEIGHT)
        .w_full()
        .flex()
        .bg(colors.tabs_bg)
        .border_b_1()
        .border_color(colors.tab_border)
        .text_size(sizes.font)
        .children(Side::BOTH.map(half))
}

fn app_menu(root: &Root, theme: &Theme, cx: &Context<Root>) -> impl IntoElement + use<> {
    let Theme { colors, sizes } = *theme;
    let title = root.model(cx).text("app.title");
    div()
        .id("app-menu")
        .role(Role::Button)
        .aria_label(title.clone())
        .on_click(Root::on::<ClickEvent>(Event::AppMenu, cx))
        .flex_none()
        .w(sizes.app_menu)
        .h_full()
        .px_2()
        .flex()
        .items_center()
        .gap_1p5()
        .hover(move |style| style.bg(colors.hover_bg))
        .child(img("app.svg").size(sizes.app_icon))
        .child(div().font_weight(FontWeight::BOLD).child(title))
        .child(icon("expand", sizes.inline_icon, colors.muted_fg))
}

fn tabs(root: &Root, side: Side, theme: &Theme, cx: &Context<Root>) -> impl IntoElement + use<> {
    let model = root.model(cx);
    let tabs = model
        .tabs(side)
        .into_iter()
        .map(|view| tab(view, theme, cx));
    let new_tab = embedded_button(
        ("new-tab", side as usize),
        "add",
        model.text("panel.newTab"),
        theme,
    )
    .mx_1()
    .mb_1p5()
    .on_click(Root::on::<ClickEvent>(Event::NewTab(side), cx));
    div()
        .id(("tabs", side as usize))
        .role(Role::TabList)
        .aria_label(
            model
                .text("panel.tabs")
                .replace("{{panel}}", &model.panel_label(side)),
        )
        .min_w_0()
        .h_full()
        .flex()
        .items_end()
        .overflow_hidden()
        .children(tabs)
        .child(new_tab)
}

fn tab(view: TabView, theme: &Theme, cx: &Context<Root>) -> impl IntoElement + use<> {
    let Theme { colors, sizes } = *theme;
    let press = |button| Event::TabPressed {
        tab: view.id.clone(),
        button,
    };
    let bg = match (view.is_current, view.is_active) {
        (true, _) => colors.tab_current_bg,
        (false, true) => colors.tab_active_bg,
        _ => gpui::transparent_black(),
    };
    let accent = if view.is_current {
        colors.tab_accent
    } else {
        bg
    };
    let edge = if view.is_active {
        colors.tab_border
    } else {
        gpui::transparent_black()
    };
    let start = format!("{}{}", view.title.start, view.title.middle);
    div()
        .id(gpui::ElementId::Name(format!("tab-{}", view.id).into()))
        .role(Role::Tab)
        .aria_label(view.title.title)
        .aria_selected(view.is_active)
        .on_mouse_down(
            MouseButton::Left,
            Root::on::<MouseDownEvent>(press(PointerButton::Primary), cx),
        )
        .on_mouse_down(
            MouseButton::Middle,
            Root::on::<MouseDownEvent>(press(PointerButton::Middle), cx),
        )
        .on_mouse_down(
            MouseButton::Right,
            Root::on_at_pointer::<MouseDownEvent>(press(PointerButton::Secondary), cx),
        )
        .h(HEIGHT - px(5.0))
        .min_w(sizes.tab_min)
        .max_w(sizes.tab_max)
        .flex()
        .flex_col()
        .rounded_t(sizes.radius_md)
        .overflow_hidden()
        .bg(bg)
        .border_l_1()
        .border_r_1()
        .border_color(edge)
        .when(!view.is_active, |tab| {
            tab.hover(move |style| style.bg(colors.hover_bg))
        })
        .child(div().flex_none().w_full().h(sizes.tab_accent).bg(accent))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .pl_2p5()
                .pr_1()
                .flex()
                .items_center()
                .gap_1()
                .when_some(view.icon, |tab, name| {
                    tab.child(icon(name, sizes.icon, colors.muted_fg))
                })
                .when(view.is_locked, |tab| {
                    tab.child(icon("lock", sizes.inline_icon, colors.muted_fg))
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .when(!start.is_empty(), |title| {
                            title.child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(colors.muted_fg)
                                    .child(start),
                            )
                        })
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .when(view.is_active, |name| name.font_weight(FontWeight::BOLD))
                                .child(view.title.name),
                        ),
                )
                .child(
                    embedded_button("close", "closeTab", view.close_label, theme)
                        // The press belongs to the X, not to the tab under it.
                        .on_mouse_down(MouseButton::Left, |_, _, cx: &mut App| {
                            cx.stop_propagation()
                        })
                        .on_click(Root::on::<ClickEvent>(Event::TabClosed(view.id), cx)),
                ),
        )
}

/// The empty part of the bar moves the window.
fn drag_area() -> impl IntoElement {
    div()
        .id("drag")
        .flex_1()
        .h_full()
        .min_w_4()
        .window_control_area(WindowControlArea::Drag)
        .on_mouse_down(
            MouseButton::Left,
            |event: &MouseDownEvent, window: &mut Window, _: &mut App| {
                // Windows does both itself for such an area.
                if cfg!(windows) {
                } else if event.click_count == 2 {
                    window.zoom_window();
                } else {
                    window.start_window_move();
                }
            },
        )
}

fn window_buttons(theme: &Theme) -> impl IntoElement + use<> {
    let sizes = theme.sizes;
    let colors = theme.colors;
    let button = |id: &'static str, label: &'static str, area, act: fn(&mut Window)| {
        let mark = match area {
            WindowControlArea::Min => div()
                .mt(px(8.0))
                .w(px(9.0))
                .h(px(2.0))
                .bg(colors.fg)
                .into_any_element(),
            WindowControlArea::Max => div()
                .size(px(9.0))
                .border_2()
                .border_color(colors.fg)
                .into_any_element(),
            _ => icon("closeTab", sizes.icon, colors.fg).into_any_element(),
        };
        div()
            .id(id)
            .role(Role::Button)
            .aria_label(label)
            .window_control_area(area)
            .when(!cfg!(windows), |button| {
                button.on_click(move |_, window, _| act(window))
            })
            .size(px(24.0))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(colors.hover_bg)
            .hover(move |style| style.bg(colors.pressed_bg))
            .child(mark)
    };
    div()
        .flex_none()
        .h_full()
        .px_2p5()
        .flex()
        .items_center()
        .gap(px(13.0))
        .child(button(
            "minimize",
            "Minimize",
            WindowControlArea::Min,
            |window| window.minimize_window(),
        ))
        .child(button(
            "maximize",
            "Maximize",
            WindowControlArea::Max,
            |window| window.zoom_window(),
        ))
        .child(button(
            "close-window",
            "Close",
            WindowControlArea::Close,
            Window::remove_window,
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_has_its_buttons_once() {
        let ours = Decorations::Client {
            tiling: gpui::Tiling::default(),
        };
        assert!(are_buttons_ours(ours));
        // Windows always leaves them to us, whatever it says.
        assert_eq!(are_buttons_ours(Decorations::Server), cfg!(windows));
    }
}
