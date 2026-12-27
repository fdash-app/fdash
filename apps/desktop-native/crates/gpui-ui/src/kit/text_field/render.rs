//! What a text field does with its actions, and its frame.

use gpui::{
    Context, CursorStyle, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    Render, Role, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _,
};

use super::element::TextElement;
use super::{
    Backspace, CONTEXT, Copy, Cut, Delete, Down, End, Home, Left, NewLine, Paste, Right, SelectAll,
    SelectDown, SelectEnd, SelectHome, SelectLeft, SelectRight, SelectUp, TextField, Up,
};
use crate::theme::Theme;

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Theme { colors, sizes } = self.theme;
        let is_focused = self.focus.is_focused(window);
        div()
            .id("text-field")
            .role(Role::TextInput)
            .aria_label(self.label.clone())
            .aria_value(self.content.clone())
            .key_context(if self.is_multiline {
                "TextField multiline"
            } else {
                CONTEXT
            })
            .track_focus(&self.focus)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(|field, _: &Backspace, window, cx| {
                field.erase_to(field.before(field.caret()), window, cx);
            }))
            .on_action(cx.listener(|field, _: &Delete, window, cx| {
                field.erase_to(field.after(field.caret()), window, cx);
            }))
            .on_action(cx.listener(|field, _: &Left, window, cx| {
                let is_empty = field.selected.is_empty();
                let to = if is_empty {
                    field.before(field.caret())
                } else {
                    field.selected.start
                };
                field.move_to(to, window, cx);
            }))
            .on_action(cx.listener(|field, _: &Right, window, cx| {
                let is_empty = field.selected.is_empty();
                let to = if is_empty {
                    field.after(field.caret())
                } else {
                    field.selected.end
                };
                field.move_to(to, window, cx);
            }))
            .on_action(cx.listener(|field, _: &SelectLeft, window, cx| {
                field.select_to(field.before(field.caret()), window, cx);
            }))
            .on_action(cx.listener(|field, _: &SelectRight, window, cx| {
                field.select_to(field.after(field.caret()), window, cx);
            }))
            .on_action(cx.listener(|field, _: &Home, window, cx| {
                field.move_to(field.end_of_row(false), window, cx);
            }))
            .on_action(cx.listener(|field, _: &End, window, cx| {
                field.move_to(field.end_of_row(true), window, cx);
            }))
            .on_action(cx.listener(|field, _: &SelectHome, window, cx| {
                field.select_to(field.end_of_row(false), window, cx);
            }))
            .on_action(cx.listener(|field, _: &Up, window, cx| {
                field.move_to(field.row_from_caret(-1.0), window, cx);
            }))
            .on_action(cx.listener(|field, _: &Down, window, cx| {
                field.move_to(field.row_from_caret(1.0), window, cx);
            }))
            .on_action(cx.listener(|field, _: &SelectUp, window, cx| {
                field.select_to(field.row_from_caret(-1.0), window, cx);
            }))
            .on_action(cx.listener(|field, _: &SelectDown, window, cx| {
                field.select_to(field.row_from_caret(1.0), window, cx);
            }))
            .on_action(cx.listener(|field, _: &NewLine, window, cx| {
                field.replace(None, "\n", window, cx);
            }))
            .on_action(cx.listener(|field, _: &SelectEnd, window, cx| {
                field.select_to(field.end_of_row(true), window, cx);
            }))
            .on_action(cx.listener(|field, _: &SelectAll, window, cx| {
                field.move_to(0, window, cx);
                field.select_to(field.content.len(), window, cx);
            }))
            .on_action(cx.listener(|field, _: &Paste, window, cx| {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let text = if field.is_multiline {
                        text.replace("\r\n", "\n")
                    } else {
                        text.replace(['\r', '\n'], " ")
                    };
                    field.replace(None, &text, window, cx);
                }
            }))
            .on_action(cx.listener(|field, _: &Copy, _, cx| field.copy_selected(cx)))
            .on_action(cx.listener(|field, _: &Cut, window, cx| {
                field.copy_selected(cx);
                field.replace(None, "", window, cx);
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::pressed))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::released))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::released))
            .on_mouse_move(cx.listener(Self::dragged))
            .w_full()
            .h(if self.is_multiline {
                sizes.text_area
            } else {
                sizes.control
            })
            .when(self.is_multiline, |field| field.py_1())
            .px_1p5()
            .flex()
            .items_center()
            .overflow_hidden()
            .bg(colors.surface)
            .text_color(colors.fg)
            .rounded(sizes.radius_md)
            .border_1()
            .border_color(if is_focused {
                colors.focus_ring
            } else {
                colors.control_border
            })
            .child(TextElement::new(
                cx.entity(),
                colors.accent,
                colors.selected_bg,
            ))
    }
}
