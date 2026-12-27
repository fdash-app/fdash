//! Buttons and links of a screen.

use fdash_app_model::screen::Id;
use fdash_app_model::{ScreenAct, Spot};
use fdash_contracts::{ScreenButtonStyle, ScreenElement, ScreenElementButton, ScreenElementLink};
use gpui::{
    AnyElement, ClickEvent, Div, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _,
};

use super::{Draw, column, name};
use crate::kit::{ButtonLook, button};

impl Draw<'_, '_> {
    /// Those of the list that are buttons.
    pub(super) fn buttons(&self, ids: &[Id], primary: Option<&Id>) -> Vec<AnyElement> {
        let elements = ids
            .iter()
            .filter_map(|id| self.view.screen.elements.get(id));
        let buttons = elements.filter_map(|element| match element {
            ScreenElement::Button(button) => Some(self.button(button, primary).into_any_element()),
            _ => None,
        });
        buttons.collect()
    }

    pub(super) fn button(&self, view: &ScreenElementButton, primary: Option<&Id>) -> Div {
        let look = if view.style == Some(ScreenButtonStyle::Danger) {
            ButtonLook::Danger
        } else if primary == Some(&view.id) {
            ButtonLook::Primary
        } else {
            ButtonLook::Plain
        };
        let label = view.label.to_string_lossy();
        let text = if view.busy {
            format!("{label} …")
        } else {
            label.into_owned()
        };
        let spoken = view.name.as_ref().unwrap_or(&view.label);
        let is_focused = self.has_part_focus(&view.id);
        let press = self.on::<ClickEvent>(ScreenAct::Do(Spot::Part(view.id.clone())));
        let is_ready = !view.disabled && !view.busy;
        let body = button(name(&view.id, ""), text, look, is_focused, &self.theme)
            .aria_label(spoken.to_string_lossy().into_owned())
            .relative()
            .children(self.mark(is_focused))
            .when(!is_ready, |button| button.opacity(0.5))
            .when(is_ready, |button| button.on_click(press));
        let error = view.error.as_ref().map(|error| {
            let failed = self.model.text("screens.pressFailed");
            let error = failed.replace("{{message}}", &error.to_string_lossy());
            let line = div().text_size(self.theme.sizes.meta);
            line.text_color(self.theme.colors.danger).child(error)
        });
        column().gap_0p5().items_start().child(body).children(error)
    }

    pub(super) fn link(&self, link: &ScreenElementLink) -> impl IntoElement + use<> {
        let label = link.label.to_string_lossy().into_owned();
        let colors = self.theme.colors;
        let is_focused = self.has_part_focus(&link.id);
        div()
            .id(name(&link.id, ""))
            .role(Role::Link)
            .aria_label(label.clone())
            .on_click(self.on::<ClickEvent>(ScreenAct::Do(Spot::Part(link.id.clone()))))
            .rounded(self.theme.sizes.radius_sm)
            .border_2()
            .border_color(if is_focused {
                colors.focus_ring
            } else {
                gpui::transparent_black()
            })
            .underline()
            .text_color(colors.accent)
            .child(label)
    }
}
