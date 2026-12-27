//! The fields and the filter of a screen.

use fdash_app_model::screen::{DraftValue, Id};
use fdash_app_model::{ScreenAct, Spot};
use fdash_contracts::{
    ScreenElementCheckbox, ScreenElementFilter, ScreenElementSelect, ScreenElementTextField,
    ScreenElementTextFieldKind, WireText,
};
use gpui::{
    ClickEvent, Div, FontWeight, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    ParentElement as _, Role, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _,
};

use super::texts::tone_of;
use super::{Draw, column, name, row};
use crate::kit::icon;

impl Draw<'_, '_> {
    /// The label above, the input, and below it what is wrong or else what it is for.
    fn field(
        &self,
        id: &Id,
        label: Option<&WireText>,
        info: Option<&WireText>,
        input: impl IntoElement,
    ) -> Div {
        let colors = self.theme.colors;
        let problem = self.model.field_problem(self.screen, id);
        let is_wrong = problem.is_some();
        let info = info.map(|info| info.to_string_lossy().into_owned());
        let below = problem.or(info).map(|text| {
            let line = div().text_size(self.theme.sizes.meta);
            line.text_color(if is_wrong {
                colors.danger
            } else {
                colors.muted_fg
            })
            .child(text)
        });
        column()
            .gap_0p5()
            .children(label.map(|label| label.to_string_lossy().into_owned()))
            .child(input)
            .children(below)
    }

    fn frame(&self, id: &Id, is_disabled: bool) -> Div {
        let colors = self.theme.colors;
        let edge = if self.has_part_focus(id) {
            colors.focus_ring
        } else if self.model.field_problem(self.screen, id).is_some() {
            colors.danger
        } else {
            colors.control_border
        };
        div()
            .min_h(self.theme.sizes.control)
            .px_1p5()
            .flex()
            .items_center()
            .rounded(self.theme.sizes.radius_md)
            .border_1()
            .border_color(edge)
            .bg(colors.surface)
            .when(is_disabled, |input| input.opacity(0.5))
    }

    pub(super) fn text_field(&self, field: &ScreenElementTextField) -> Div {
        let is_search = field.kind == Some(ScreenElementTextFieldKind::Search);
        let label = (!is_search).then_some(&field.label);
        let is_used = self.has_part_focus(&field.id);
        if let Some(input) = self.field.filter(|_| is_used) {
            let input = div().relative().child(input.clone());
            let input = input.children(self.mark(true));
            return self.field(&field.id, label, field.info.as_ref(), input);
        }
        let value = match self.screen.value(&field.id) {
            Some(DraftValue::Text(text)) => text.to_string_lossy().into_owned(),
            _ => String::new(),
        };
        let is_empty = value.is_empty();
        let shown = if !is_empty {
            value
        } else if field.mixed {
            self.text("screens.mixed")
        } else {
            let hint = field.placeholder.as_ref();
            let hint = hint.or_else(|| is_search.then_some(&field.label));
            let hint = hint.map(|hint| hint.to_string_lossy().into_owned());
            hint.unwrap_or_default()
        };
        let text = div()
            .min_w_0()
            .when(!field.multiline, |text| text.truncate());
        let text = text.when(is_empty, |text| text.text_color(self.theme.colors.muted_fg));
        let focus = ScreenAct::Focus(Spot::Part(field.id.clone()));
        let input = self
            .frame(&field.id, field.disabled)
            .id(name(&field.id, ""))
            .role(Role::TextInput)
            .aria_label(field.label.to_string_lossy().into_owned())
            .cursor_text()
            .when(field.multiline, |input| {
                let height = self.theme.sizes.text_area;
                input.h(height).py_1().items_start().overflow_hidden()
            })
            .when(!field.disabled, |input| {
                input.on_mouse_down(MouseButton::Left, self.on::<MouseDownEvent>(focus))
            })
            .child(text.child(shown));
        self.field(&field.id, label, field.info.as_ref(), input)
    }

    pub(super) fn checkbox(&self, field: &ScreenElementCheckbox) -> Div {
        let (colors, sizes) = (self.theme.colors, self.theme.sizes);
        let is_on = self.screen.value(&field.id) == Some(DraftValue::Bool(true));
        let label = field.label.to_string_lossy().into_owned();
        let edge = if self.has_part_focus(&field.id) {
            colors.focus_ring
        } else {
            colors.control_border
        };
        let mark = div()
            .flex_none()
            .size(sizes.icon)
            .rounded(sizes.radius_sm)
            .border_1()
            .border_color(edge)
            .when(is_on, |mark| {
                mark.bg(colors.accent)
                    .child(icon("done", sizes.inline_icon, colors.accent_fg))
            });
        let press = self.on::<ClickEvent>(ScreenAct::Do(Spot::Part(field.id.clone())));
        let check = row()
            .id(name(&field.id, ""))
            .role(Role::CheckBox)
            .aria_label(label.clone())
            .aria_toggled(is_on.into())
            .when(field.disabled, |check| check.opacity(0.5))
            .when(!field.disabled, |check| check.on_click(press))
            .child(mark)
            .child(label);
        self.field(&field.id, None, field.info.as_ref(), check)
    }

    pub(super) fn select(&self, field: &ScreenElementSelect) -> Div {
        let value = self.screen.value(&field.id);
        let mut options = field.options.iter();
        let chosen = options.find(|one| value == Some(DraftValue::Text(one.key.clone())));
        let chosen = chosen.map(|one| one.label.to_string_lossy().into_owned());
        let open = self.on_at_pointer::<ClickEvent>(ScreenAct::Do(Spot::Part(field.id.clone())));
        let sizes = self.theme.sizes;
        let input = self
            .frame(&field.id, field.disabled)
            .relative()
            .children(self.mark(self.has_part_focus(&field.id)))
            .id(name(&field.id, ""))
            .role(Role::ComboBox)
            .aria_label(field.label.to_string_lossy().into_owned())
            .justify_between()
            .when(!field.disabled, |input| input.on_click(open))
            .child(div().min_w_0().truncate().child(chosen.unwrap_or_default()))
            .child(icon(
                "expand",
                sizes.inline_icon,
                self.theme.colors.muted_fg,
            ));
        self.field(&field.id, Some(&field.label), field.info.as_ref(), input)
    }

    pub(super) fn filter(&self, filter: &ScreenElementFilter) -> impl IntoElement + use<> {
        let (colors, sizes) = (self.theme.colors, self.theme.sizes);
        let value = self.screen.value(&filter.id);
        let is_focused = self.has_part_focus(&filter.id);
        let options = filter.options.iter().map(|option| {
            let is_chosen = value == Some(DraftValue::Text(option.key.clone()));
            let label = option.label.to_string_lossy().into_owned();
            let muted = div().text_color(colors.muted_fg);
            let count = option
                .count
                .map(|count| muted.child(self.model.count(count)));
            let tone = option.tone.map(|tone| tone_of(tone, &self.theme));
            let edge = match (is_chosen, is_focused) {
                (true, true) => colors.focus_ring,
                _ => gpui::transparent_black(),
            };
            let choose = ScreenAct::Choose {
                id: filter.id.clone(),
                key: option.key.clone(),
            };
            div()
                .id(name(&filter.id, option.key.to_string_lossy()))
                .role(Role::RadioButton)
                .aria_label(label.clone())
                .aria_selected(is_chosen)
                .when(!filter.disabled, |option| {
                    option.on_click(self.on::<ClickEvent>(choose))
                })
                .h(sizes.control)
                .px_2()
                .flex()
                .items_center()
                .gap_1p5()
                .rounded(sizes.radius_md)
                .border_2()
                .border_color(edge)
                .when(is_chosen, |option| {
                    option
                        .bg(colors.accent_tint)
                        .font_weight(FontWeight::MEDIUM)
                })
                .hover(move |style| style.bg(colors.hover_bg))
                .children(
                    tone.and_then(|(sign, color)| Some(icon(sign?, sizes.inline_icon, color))),
                )
                .child(label)
                .children(count)
        });
        div()
            .id(name(&filter.id, ""))
            .role(Role::RadioGroup)
            .aria_label(filter.label.to_string_lossy().into_owned())
            .flex()
            .flex_wrap()
            .gap_1()
            .when(filter.disabled, |bar| bar.opacity(0.5))
            .children(options)
    }
}
