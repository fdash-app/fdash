//! A menu, at the pointer or by what it belongs to.

use fdash_app_model::view::ActionView;
use fdash_app_model::{Event, MenuKind, Side};
use gpui::{
    ClickEvent, Context, InteractiveElement as _, IntoElement, MouseDownEvent, ParentElement as _,
    Pixels, Point, Role, StatefulInteractiveElement as _, Styled as _, anchored, deferred, div,
    point, prelude::FluentBuilder as _, px,
};

use super::{Root, header};
use crate::kit::icon;
use crate::theme::Theme;
use crate::web::covering;

pub fn menu(
    root: &Root,
    theme: &Theme,
    height: Pixels,
    cx: &Context<Root>,
) -> Option<impl IntoElement + use<>> {
    let Theme { colors, sizes } = *theme;
    let model = root.model(cx);
    let view = model.menu()?;
    let (kind, side) = model.menu_place()?;
    let has_checks = view.items.iter().any(|item| item.is_checked.is_some());
    let focused = view.focused;
    let items = view.items.into_iter().enumerate();
    let items =
        items.map(|(index, item)| row(item, index, focused == Some(index), has_checks, theme, cx));
    let popup = div()
        .id("menu")
        .role(Role::Menu)
        .aria_label(view.title)
        .occlude()
        .on_mouse_down_out(Root::on::<MouseDownEvent>(Event::MenuClosed, cx))
        .min_w(px(220.0))
        .max_h(height - px(8.0))
        .overflow_y_scroll()
        .p_1()
        .flex()
        .flex_col()
        .rounded(sizes.radius_lg)
        .bg(colors.surface)
        .border_1()
        .border_color(colors.border)
        .shadow_lg()
        .children(items);
    let popup = anchored()
        .position(place(root, kind, side, theme, cx))
        .snap_to_window_with_margin(px(4.0))
        .child(covering(root, cx).child(popup));
    Some(deferred(popup).with_priority(1))
}

fn row(
    item: ActionView,
    index: usize,
    is_focused: bool,
    has_checks: bool,
    theme: &Theme,
    cx: &Context<Root>,
) -> impl IntoElement + use<> {
    let Theme { colors, sizes } = *theme;
    let color = if item.is_enabled {
        colors.fg
    } else {
        colors.muted_fg.opacity(0.7)
    };
    let ring = if is_focused {
        colors.focus_ring
    } else {
        gpui::transparent_black()
    };
    let is_checked = item.is_checked == Some(true);
    div()
        .id(("item", index))
        .role(Role::MenuItem)
        .aria_label(item.text.clone())
        .when(item.is_enabled, |row| {
            row.hover(move |style| style.bg(colors.hover_bg))
                .on_click(Root::on::<ClickEvent>(Event::MenuPressed(index), cx))
        })
        .h(px(27.0))
        .flex_none()
        .px_1p5()
        .flex()
        .items_center()
        .gap_2()
        .rounded(sizes.radius_md)
        .border_2()
        .border_color(ring)
        .when(is_focused, |row| row.bg(colors.hover_bg))
        .text_color(color)
        .when(has_checks, |row| {
            let mark = div().size(sizes.inline_icon).flex_none();
            row.child(mark.when(is_checked, |mark| {
                mark.child(icon("done", sizes.inline_icon, colors.accent))
            }))
        })
        .when(!item.icon.is_empty(), |row| {
            row.child(icon(&item.icon, sizes.icon, color))
        })
        .child(div().flex_1().whitespace_nowrap().child(item.text))
        .children(item.hint.map(|hint| {
            div()
                .pl_4()
                .text_size(sizes.meta)
                .text_color(colors.muted_fg)
                .whitespace_nowrap()
                .child(hint)
        }))
}

fn place(
    root: &Root,
    kind: MenuKind,
    side: Side,
    theme: &Theme,
    cx: &Context<Root>,
) -> Point<Pixels> {
    if kind == MenuKind::App {
        return point(px(4.0), header::HEIGHT);
    }
    if let Some(pointer) = root.pointer {
        return pointer;
    }
    if kind == MenuKind::Screen {
        return root.screens.spot.get().bottom_left();
    }
    let scroll = root.lists.get(side).scroll.0.borrow();
    let list = scroll.base_handle.bounds();
    let cursor = match root.model(cx).body(side) {
        fdash_app_model::view::BodyView::List {
            cursor: Some(cursor),
            ..
        } => cursor,
        _ => return list.origin,
    };
    #[expect(clippy::cast_precision_loss, reason = "a place on the screen")]
    let below = theme.sizes.row * (cursor + 1) as f32 + scroll.base_handle.offset().y;
    list.origin + point(px(28.0), below)
}
