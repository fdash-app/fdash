//! Every dialog of the app with one component: the model says which parts it has.

use fdash_app_model::{Dialog, DialogPart, Event, Tone};
use gpui::{
    ClickEvent, Context, Div, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, ParentElement as _, Role, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px,
};

use super::Root;
use crate::kit::{ButtonLook, button, icon};
use crate::theme::Theme;
use crate::web::covering;

pub fn dialog(root: &Root, theme: &Theme, cx: &Context<Root>) -> Option<impl IntoElement + use<>> {
    let Theme { colors, sizes } = *theme;
    let dialog = root.model(cx).dialog()?.clone();
    let lines = dialog.lines.iter().map(|line| div().child(line.clone()));
    let error = dialog
        .error
        .clone()
        .map(|error| div().text_color(colors.danger).child(error));
    let field = dialog
        .field
        .as_ref()
        .zip(root.field.as_ref())
        .map(|(field, (_, input))| {
            div()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|root, _, _, cx| root.send(Event::FieldPressed, cx)),
                )
                .flex()
                .flex_col()
                .gap_1()
                .child(field.label.clone())
                .child(input.clone())
        });
    let card = div()
        .id("dialog")
        .role(Role::Dialog)
        .aria_label(dialog.title.clone())
        .w(px(448.0))
        .max_h(gpui::relative(0.9))
        .flex()
        .flex_col()
        .rounded(sizes.radius_lg)
        .bg(colors.surface)
        .border_1()
        .border_color(colors.border)
        .shadow_lg()
        .child(
            div()
                .id("dialog-body")
                .min_h_0()
                .overflow_y_scroll()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::BOLD)
                        .child(dialog.title.clone()),
                )
                .children(lines)
                .when(!dialog.items.is_empty(), |body| body.child(items(&dialog)))
                .when(!dialog.details.is_empty(), |body| {
                    body.child(details(&dialog, theme))
                })
                .children(field)
                .children(choice(&dialog, theme, cx))
                .children(check(&dialog, theme, cx))
                .children(error),
        )
        .child(buttons(&dialog, theme, cx));
    let layer = covering(root, cx)
        .id("backdrop")
        // Nothing below gets the pointer.
        .occlude()
        .on_mouse_down(
            MouseButton::Left,
            |_: &MouseDownEvent, _, cx: &mut gpui::App| cx.stop_propagation(),
        )
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(colors.backdrop)
        .child(card);
    Some(layer)
}

fn items(dialog: &Dialog) -> Div {
    let items = dialog.items.iter();
    div().pl_2().flex().flex_col().children(items.map(|name| {
        div()
            .flex()
            .gap_2()
            .child("•")
            .child(div().min_w_0().truncate().child(name.clone()))
    }))
}

fn details(dialog: &Dialog, theme: &Theme) -> Div {
    let muted = theme.colors.muted_fg;
    div()
        .flex()
        .flex_col()
        .gap_1()
        .children(dialog.details.iter().map(|(term, value)| {
            div()
                .flex()
                .gap_4()
                .child(
                    div()
                        .flex_none()
                        .w(px(110.0))
                        .text_color(muted)
                        .child(term.clone()),
                )
                .child(div().flex_1().min_w_0().child(value.clone()))
        }))
}

fn choice(dialog: &Dialog, theme: &Theme, cx: &Context<Root>) -> Option<Div> {
    let Theme { colors, sizes } = *theme;
    let choice = dialog.choice.as_ref()?;
    let is_focused = dialog.focus == DialogPart::Choice;
    let options = choice.options.iter().enumerate().map(|(index, (_, text))| {
        let is_chosen = index == choice.chosen;
        let edge = match (is_chosen, is_focused) {
            (true, true) => colors.focus_ring,
            (true, false) => colors.accent,
            _ => colors.control_border,
        };
        div()
            .id(("option", index))
            .role(Role::RadioButton)
            .aria_label(text.clone())
            .aria_selected(is_chosen)
            .on_click(Root::on::<ClickEvent>(Event::DialogChosen(index), cx))
            .h(sizes.control)
            .px_2()
            .flex()
            .items_center()
            .rounded(sizes.radius_md)
            .border_1()
            .border_color(edge)
            .when(is_chosen, |option| option.bg(colors.accent_tint))
            .when(!is_chosen, |option| {
                option.hover(move |style| style.bg(colors.hover_bg))
            })
            .child(text.clone())
    });
    let group = div()
        .id("options")
        .role(Role::RadioGroup)
        .aria_label(choice.label.clone());
    let group = group.flex().flex_wrap().gap_1p5().children(options);
    Some(
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(choice.label.clone())
            .child(group),
    )
}

fn check(dialog: &Dialog, theme: &Theme, cx: &Context<Root>) -> Option<impl IntoElement + use<>> {
    let Theme { colors, sizes } = *theme;
    let check = dialog.check.as_ref()?;
    let ring = if dialog.focus == DialogPart::Check {
        colors.focus_ring
    } else {
        colors.control_border
    };
    let mark = div()
        .size(sizes.icon)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(sizes.radius_sm)
        .border_1()
        .border_color(ring)
        .when(check.is_on, |mark| {
            mark.bg(colors.accent)
                .child(icon("done", sizes.inline_icon, colors.accent_fg))
        });
    let toggled = if check.is_on {
        gpui::Toggled::True
    } else {
        gpui::Toggled::False
    };
    let check = div()
        .id("check")
        .role(Role::CheckBox)
        .aria_label(check.text.clone())
        .aria_toggled(toggled)
        .on_click(Root::on::<ClickEvent>(Event::DialogToggled, cx))
        .flex()
        .items_center()
        .gap_2()
        .child(mark)
        .child(check.text.clone());
    Some(check)
}

fn buttons(dialog: &Dialog, theme: &Theme, cx: &Context<Root>) -> Div {
    let buttons = dialog.buttons.iter().enumerate().map(|(index, view)| {
        let look = match view.tone {
            Tone::Plain => ButtonLook::Plain,
            Tone::Primary => ButtonLook::Primary,
            Tone::Danger => ButtonLook::Danger,
        };
        let is_focused = dialog.focus == DialogPart::Button(index);
        button(
            ("button", index),
            view.text.clone(),
            look,
            is_focused,
            theme,
        )
        .when(dialog.is_busy, |button| button.opacity(0.6))
        .on_click(Root::on::<ClickEvent>(Event::DialogPressed(index), cx))
    });
    div()
        .flex_none()
        .px_3()
        .py_1p5()
        .flex()
        .flex_wrap()
        .justify_end()
        .gap_1()
        .border_t_1()
        .border_color(theme.colors.border)
        .children(buttons)
}
