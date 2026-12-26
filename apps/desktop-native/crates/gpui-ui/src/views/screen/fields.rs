//! The fields, the filter and the progress of a described screen.

use fdash_app_model::screen::{FilterOption, ScreenAction, ScreenField};
use gpui::{
    Context, Div, FontWeight, InteractiveElement as _, ParentElement as _, Role,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _, px, relative,
};

use super::{ScreenView, column, name, row};
use crate::theme::Theme;

impl ScreenView {
    pub(super) fn progress(&self, label: &str, share: Option<f64>) -> Div {
        let Theme { colors, sizes } = self.theme;
        #[expect(clippy::cast_possible_truncation, reason = "a share of a width")]
        let done = relative(share.unwrap_or_default() as f32);
        let bar = div()
            .h(px(6.0))
            .w_full()
            .rounded(sizes.radius_sm)
            .bg(colors.hover_bg);
        column().gap_1().child(label.to_owned()).child(
            bar.child(
                div()
                    .h_full()
                    .w(done)
                    .rounded(sizes.radius_sm)
                    .bg(colors.accent),
            ),
        )
    }

    pub(super) fn input(&self, field: &ScreenField) -> Div {
        let Theme { colors, sizes } = self.theme;
        let edge = if field.error.is_some() {
            colors.danger
        } else {
            colors.control_border
        };
        div()
            .h(sizes.control)
            .px_1p5()
            .flex()
            .items_center()
            .rounded(sizes.radius_md)
            .border_1()
            .border_color(edge)
            .when(field.is_disabled, |input| input.opacity(0.5))
    }

    pub(super) fn field(&self, field: &ScreenField, input: Div) -> Div {
        let colors = self.theme.colors;
        let error = field
            .error
            .clone()
            .map(|error| div().text_color(colors.danger).child(error));
        let info = field.info.clone().filter(|_| error.is_none());
        let below = info
            .map(|info| div().text_color(colors.muted_fg).child(info))
            .or(error);
        div()
            .flex()
            .flex_col()
            .gap_0p5()
            .child(field.label.clone())
            .child(input)
            .children(below)
    }

    pub(super) fn filter(
        &self,
        id: &str,
        value: &str,
        options: &[FilterOption],
        cx: &Context<Self>,
    ) -> Div {
        let Theme { colors, sizes } = self.theme;
        let options = options.iter().map(|option| {
            let is_chosen = option.key == value;
            let choose = ScreenAction::Change {
                id: id.to_owned(),
                value: option.key.clone(),
            };
            let count = option
                .count
                .map(|count| div().text_color(colors.muted_fg).child(count.to_string()));
            div()
                .id(name(&format!("{id}/{}", option.key)))
                .role(Role::RadioButton)
                .aria_label(option.label.clone())
                .aria_selected(is_chosen)
                .on_click(Self::tells(choose, cx))
                .h(sizes.control)
                .px_2()
                .flex()
                .items_center()
                .gap_1p5()
                .rounded(sizes.radius_md)
                .when(is_chosen, |option| {
                    option
                        .bg(colors.accent_tint)
                        .font_weight(FontWeight::MEDIUM)
                })
                .hover(move |style| style.bg(colors.hover_bg))
                .child(option.label.clone())
                .children(count)
        });
        row().gap_1().children(options)
    }
}
