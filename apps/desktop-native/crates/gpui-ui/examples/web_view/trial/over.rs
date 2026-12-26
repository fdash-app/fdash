//! What lies over the web view: a menu and a tooltip in a hole of it, a dialog over its picture.

use fdash_gpui_ui::theme::Theme;
use fdash_web_view::Place;
use gpui::{
    AnyElement, Bounds, Context, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    StatefulInteractiveElement as _, Styled as _, canvas, div, prelude::FluentBuilder as _, px,
};

use crate::web_area::place_of;

use super::{Over, Trial};

impl Trial {
    /// What lies over the web view, and tells where it is so that a hole is cut.
    pub(super) fn over(&self, theme: &Theme, cx: &Context<Self>) -> Option<AnyElement> {
        let over = self.over?;
        let colors = theme.colors;
        if over == Over::Dialog {
            let dialog = div()
                .w(px(360.0))
                .p_4()
                .rounded_md()
                .bg(colors.surface)
                .border_1()
                .border_color(colors.border)
                .shadow_lg()
                .child("A dialog over the page. ");
            let backdrop = div()
                .absolute()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(colors.backdrop)
                .child(dialog);
            return Some(backdrop.into_any_element());
        }
        // Over a page below the window any shape and shadow will do.
        let is_free = cfg!(target_os = "linux") || self.area.read(cx).is_below;
        let has_hole = over != Over::MenuWithoutHole && !is_free;
        let area = self.area.downgrade();
        let rows: &[&str] = if over == Over::Tooltip {
            &["A tooltip over the page"]
        } else {
            &[
                "Open",
                "Open with...",
                "Copy",
                "Rename",
                "Delete",
                "Properties",
            ]
        };
        let popup = div()
            .absolute()
            .top(px(90.0))
            .left(self.left - px(60.0))
            .w(px(240.0))
            .p_1()
            .bg(colors.surface)
            .border_1()
            .border_color(colors.border)
            .occlude()
            .on_mouse_down_out(cx.listener(|trial, _, _, cx| {
                trial.say("a click beside the menu", cx);
                trial.lay(None, cx);
            }))
            .when(is_free, |popup| popup.rounded_lg().shadow_xl())
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, window, cx| {
                        if has_hole {
                            // With the border.
                            let own: Place =
                                place_of(bounds.dilate(px(1.0)), window.scale_factor());
                            let _ = area.update(cx, |area, _| area.cut(&[own]));
                        }
                    },
                    |_, (), _, _| (),
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .children(rows.iter().enumerate().map(|(index, text)| {
                div()
                    .id(index)
                    .px_2()
                    .py_1()
                    .hover(|style| style.bg(colors.hover_bg))
                    .on_click(cx.listener(move |trial, _, _, cx| {
                        trial.say(&format!("menu item {index} pressed"), cx);
                        trial.lay(None, cx);
                    }))
                    .child(*text)
            }));
        Some(popup.into_any_element())
    }
}
