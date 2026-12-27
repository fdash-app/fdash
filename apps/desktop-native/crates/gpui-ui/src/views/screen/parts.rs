//! What holds other parts: columns, sections, the split, bars and dialogs.

use fdash_app_model::screen::Id;
use fdash_app_model::screen::arrange::{Block, blocks_of, details_border, stand_beside};
use fdash_app_model::{ScreenAct, Spot};
use fdash_contracts::{ScreenElement, ScreenElementSection, ScreenElementSplit};
use gpui::{
    AnyElement, ClickEvent, Div, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Role, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, relative, rems,
};

use super::{Draw, column, name, row};
use crate::kit::{ButtonLook, button, icon};

impl Draw<'_, '_> {
    /// Parts below each other that scroll together; one that fills takes the height that is left.
    pub(super) fn column(
        &self,
        id: &str,
        blocks: &[Block],
        primary: Option<&Id>,
        before: Vec<AnyElement>,
    ) -> AnyElement {
        let tab = self.screen.tab();
        let scroll = self.root.screens.column(tab, id);
        let inside = Draw {
            column: Some(&scroll),
            ..*self
        };
        let last = blocks.len().saturating_sub(1);
        let has_before = !before.is_empty();
        let drawn = blocks.iter().enumerate().filter_map(|(at, block)| {
            let fills = matches!(block, Block::One { fills: true, .. });
            let block = inside.block(block, primary)?;
            Some(if fills {
                let place = div().flex_1().min_h(rems(14.0)).min_w_0();
                place.flex().flex_col().child(block)
            } else {
                let place = div().flex_none().px_3().child(block);
                place
                    .when(at == 0 && !has_before, gpui::Styled::pt_3)
                    .when(at == last, gpui::Styled::pb_3)
            })
        });
        let before = before.into_iter().enumerate().map(|(at, one)| {
            let place = div().flex_none().px_3().child(one);
            place.when(at == 0, gpui::Styled::pt_3)
        });
        div()
            .id(gpui::SharedString::from(format!("screen {tab} {id}")))
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .flex()
            .flex_col()
            .gap_3()
            .children(before)
            .children(drawn)
            .into_any_element()
    }

    pub(super) fn block(&self, block: &Block, primary: Option<&Id>) -> Option<AnyElement> {
        let all = |ids: &[Id]| {
            let parts = ids.iter().filter_map(|id| self.one(id, false, primary));
            parts.collect::<Vec<_>>()
        };
        Some(match block {
            Block::One { id, fills } => self.one(id, *fills, primary)?,
            Block::Buttons(ids) => row().flex_wrap().children(all(ids)).into_any_element(),
            Block::Fields(ids) => {
                let place = |part| {
                    let place = div().flex_1().flex_basis(rems(12.0)).min_w(rems(12.0));
                    place.child(part)
                };
                let fields = all(ids).into_iter().map(place);
                let grid = div().flex().flex_wrap().items_start().gap_3();
                grid.children(fields).into_any_element()
            }
        })
    }

    /// The parts of a list among others: nothing fills there.
    pub(super) fn blocks(&self, ids: &[Id], primary: Option<&Id>) -> Vec<AnyElement> {
        let blocks = blocks_of(&self.view.screen, ids, false);
        let blocks = blocks.iter().filter_map(|block| self.block(block, primary));
        blocks.collect()
    }

    /// One element by its type; one that this app does not know is left out.
    pub(super) fn one(&self, id: &Id, fills: bool, primary: Option<&Id>) -> Option<AnyElement> {
        Some(match self.view.screen.elements.get(id)? {
            ScreenElement::Section(section) => self.section(section, primary).into_any_element(),
            ScreenElement::Split(split) => self.split(split, primary).into_any_element(),
            ScreenElement::Toolbar(toolbar) => self.toolbar(toolbar, primary).into_any_element(),
            ScreenElement::Text(text) => self.plain(text).into_any_element(),
            ScreenElement::Banner(banner) => {
                let buttons = self.buttons(banner.children.as_deref().unwrap_or_default(), primary);
                let text = banner.text.to_string_lossy().into_owned();
                self.notice(banner.tone, text, buttons).into_any_element()
            }
            ScreenElement::Progress(progress) => self.progress(progress).into_any_element(),
            ScreenElement::Button(button) => self.button(button, primary).into_any_element(),
            ScreenElement::Link(link) => self.link(link).into_any_element(),
            ScreenElement::TextField(field) => self.text_field(field).into_any_element(),
            ScreenElement::Checkbox(field) => self.checkbox(field).into_any_element(),
            ScreenElement::Select(field) => self.select(field).into_any_element(),
            ScreenElement::Filter(filter) => self.filter(filter).into_any_element(),
            ScreenElement::Table(table) => self.table(table, fills, primary).into_any_element(),
            ScreenElement::Cards(cards) => self.cards(cards).into_any_element(),
            ScreenElement::Facts(facts) => self.facts(facts).into_any_element(),
            ScreenElement::Image(image) => {
                let alt = image.alt.to_string_lossy().into_owned();
                div()
                    .text_color(self.theme.colors.muted_fg)
                    .child(alt)
                    .into_any_element()
            }
            // Their places are of their own; texts to insert need several fields at once.
            ScreenElement::Screen(_)
            | ScreenElement::Footer(_)
            | ScreenElement::Dialog(_)
            | ScreenElement::Snippets(_) => return None,
        })
    }

    fn section(&self, section: &ScreenElementSection, primary: Option<&Id>) -> Div {
        let colors = self.theme.colors;
        let spot = Spot::Fold(section.id.clone());
        let is_folded = self.screen.is_folded(section);
        let is_focused = self.has_focus(&spot);
        let title = section.title.to_string_lossy().into_owned();
        let label = title.clone();
        let title = row().flex_1().min_w_0().font_weight(FontWeight::BOLD);
        let title = title.relative().children(self.mark(is_focused));
        let title = if section.collapsed.is_some() {
            let sign = if is_folded { "submenu" } else { "expand" };
            title
                .id(name(&section.id, "fold"))
                .role(Role::Button)
                .aria_label(label.clone())
                .aria_expanded(!is_folded)
                .rounded(self.theme.sizes.radius_sm)
                .border_2()
                .border_color(if is_focused {
                    colors.focus_ring
                } else {
                    gpui::transparent_black()
                })
                .on_click(self.on::<ClickEvent>(ScreenAct::Do(spot)))
                .child(icon(sign, self.theme.sizes.icon, colors.muted_fg))
                .child(label)
                .into_any_element()
        } else {
            title.child(label).into_any_element()
        };
        let actions = self.buttons(section.actions.as_deref().unwrap_or_default(), primary);
        let head = row().child(title).children(actions);
        let children = || self.blocks(&section.children, primary);
        column().child(head).when(!is_folded, |section| {
            section.child(column().gap_3().children(children()))
        })
    }

    /// The details beside what they belong to, or over it in a narrow tab.
    fn split(&self, split: &ScreenElementSplit, primary: Option<&Id>) -> Div {
        let colors = self.theme.colors;
        let width = self.screen.width();
        let is_beside = stand_beside(width);
        let details = split.details.as_ref();
        let covers = !is_beside && details.is_some_and(|details| details.open);
        let column_of = |part: &str, ids: &[Id]| {
            let blocks = blocks_of(&self.view.screen, ids, true);
            let id = format!("{} {part}", split.id.to_string_lossy());
            self.column(&id, &blocks, primary, Vec::new())
        };
        let frame = div().flex_1().min_h_0().flex().border_t_1();
        let frame = frame.border_color(colors.border);
        let side = || div().h_full().min_w_0().flex().flex_col();
        let shown = details.filter(|_| is_beside || covers).map(|details| {
            let back = covers.then(|| {
                let spot = Spot::Leave(split.id.clone());
                let is_focused = self.has_focus(&spot);
                let text = self.text("screens.back");
                let back = button(
                    name(&split.id, "back"),
                    text,
                    ButtonLook::Plain,
                    is_focused,
                    &self.theme,
                );
                back.on_click(self.on::<ClickEvent>(ScreenAct::Do(spot)))
            });
            let title = div().flex_1().min_w_0().truncate();
            let title = title.font_weight(FontWeight::BOLD);
            let title = title.child(details.title.to_string_lossy().into_owned());
            let actions = self.buttons(details.actions.as_deref().unwrap_or_default(), primary);
            let head = row().flex_none().px_3().py_1().border_b_1();
            let head = head.border_color(colors.border).children(back);
            // Other details are scrolled on their own.
            let part = format!("details {}", details.record.to_string_lossy());
            side()
                .child(head.child(title).children(actions))
                .child(column_of(&part, &details.children))
        });
        if covers {
            return frame.children(shown.map(|side| side.w_full()));
        }
        let main = column_of("main", &split.main);
        let empty = split
            .empty
            .as_ref()
            .filter(|_| is_beside && shown.is_none());
        let empty = empty.map(|text| {
            let text = text.to_string_lossy().into_owned();
            let empty = side().items_center().justify_center().p_4();
            empty.text_color(colors.muted_fg).child(text)
        });
        let Some(beside) = shown.or(empty) else {
            return frame.child(side().w_full().child(main));
        };
        #[expect(clippy::cast_possible_truncation, reason = "a share of a width")]
        let share = details_border(width, split.share, None).ratio as f32 / 100.0;
        frame
            .child(side().w(relative(share)).child(main))
            .child(beside.flex_1().border_l_1().border_color(colors.border))
    }
}
