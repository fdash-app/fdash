//! What stands around the parts: a toolbar, the footer, and a dialog over them.

use fdash_app_model::screen::Id;
use fdash_app_model::screen::arrange::{Block, blocks_of, footer_parts};
use fdash_app_model::{ScreenAct, Spot};
use fdash_contracts::{ScreenElement, ScreenElementToolbar};
use gpui::{
    AnyElement, ClickEvent, Div, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, ParentElement as _, Role, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, relative, rems,
};

use super::{Draw, column, name, row};
use crate::kit::{ButtonLook, button};

impl Draw<'_, '_> {
    /// Buttons that are rare stand in a menu; the others go on in another line where there is no room.
    pub(super) fn toolbar(&self, toolbar: &ScreenElementToolbar, primary: Option<&Id>) -> Div {
        let is_rare = |id: &&Id| {
            let element = self.view.screen.elements.get(id);
            let is_rare = matches!(element, Some(ScreenElement::Button(button)) if button.rare);
            is_rare && primary != Some(*id)
        };
        let (rare, shown): (Vec<&Id>, Vec<&Id>) = toolbar.children.iter().partition(is_rare);
        let shown = shown.into_iter().filter_map(|id| {
            let grows = matches!(
                self.view.screen.elements.get(id),
                Some(ScreenElement::TextField(_))
            );
            let part = self.one(id, false, primary)?;
            Some(
                div()
                    .when(grows, |part| part.flex_1().min_w(rems(12.0)))
                    .child(part),
            )
        });
        let more = (!rare.is_empty()).then(|| {
            let act = ScreenAct::More(rare.into_iter().cloned().collect());
            let text = self.text("screens.more");
            let id = name(&toolbar.id, "more");
            let more = button(id, text, ButtonLook::Plain, false, &self.theme);
            more.on_click(self.on_at_pointer::<ClickEvent>(act))
        });
        row().flex_wrap().children(shown).children(more)
    }

    pub(super) fn footer(&self, id: &Id, primary: Option<&Id>) -> Div {
        let parts = footer_parts(&self.view.screen, id, self.screen.width());
        let texts = column().gap_1().flex_1().min_w_0();
        row()
            .flex_none()
            .flex_wrap()
            .px_3()
            .py_1p5()
            .bg(self.theme.colors.surface)
            .border_t_1()
            .border_color(self.theme.colors.border)
            .child(texts.children(self.blocks(&parts.texts, primary)))
            .children(self.buttons(&parts.buttons, primary))
    }

    /// Over the panel of its screen; the buttons at its end are its actions.
    pub(super) fn dialog(&self, id: &Id, primary: Option<&Id>) -> Option<AnyElement> {
        let Some(ScreenElement::Dialog(dialog)) = self.view.screen.elements.get(id) else {
            return None;
        };
        let (colors, sizes) = (self.theme.colors, self.theme.sizes);
        let mut blocks = blocks_of(&self.view.screen, &dialog.children, false);
        let actions = match blocks.pop() {
            Some(Block::Buttons(ids)) => self.buttons(&ids, primary),
            other => {
                blocks.extend(other);
                let spot = Spot::Leave(id.clone());
                let look = ButtonLook::Plain;
                let is_focused = self.has_focus(&spot);
                let text = self.text("screens.close");
                let close = button(name(id, "close"), text, look, is_focused, &self.theme);
                let close = close.on_click(self.on::<ClickEvent>(ScreenAct::Do(spot)));
                vec![close.into_any_element()]
            }
        };
        let parts = blocks.iter().filter_map(|block| self.block(block, primary));
        let title = dialog.title.to_string_lossy().into_owned();
        let from = div().text_size(sizes.meta).text_color(colors.muted_fg);
        let body = column().gap_3().id(name(id, "body")).min_h_0().p_4();
        let body = body
            .overflow_y_scroll()
            .child(div().font_weight(FontWeight::BOLD).child(title.clone()))
            .children(parts)
            .child(from.child(self.model.screen_plugin(self.screen)));
        let bar = row().flex_none().flex_wrap().justify_end().px_3().py_1p5();
        let card = div()
            .id(name(id, "dialog"))
            .role(Role::Dialog)
            .aria_label(title)
            .w(rems(34.0))
            .max_w(relative(0.94))
            .max_h(relative(0.9))
            .flex()
            .flex_col()
            .rounded(sizes.radius_lg)
            .bg(colors.surface)
            .border_1()
            .border_color(colors.border)
            .shadow_lg()
            .child(body)
            .child(
                bar.border_t_1()
                    .border_color(colors.border)
                    .children(actions),
            );
        Some(
            div()
                .id(name(id, "backdrop"))
                // Nothing below gets the pointer.
                .occlude()
                .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, _| ())
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(colors.backdrop)
                .child(card)
                .into_any_element(),
        )
    }
}
