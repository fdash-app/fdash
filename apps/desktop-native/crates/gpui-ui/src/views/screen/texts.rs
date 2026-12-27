//! What a screen only says: texts, notices, progress, facts, and the cards to choose from.

use fdash_app_model::screen::arrange::numbered_cards;
use fdash_app_model::{ScreenAct, Spot};
use fdash_contracts::{
    ScreenElementCards, ScreenElementFacts, ScreenElementProgress, ScreenElementText,
    ScreenElementTextStyle, ScreenTone, WireText,
};
use gpui::{
    AnyElement, ClickEvent, Div, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Role, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, px, relative, rems,
};

use super::{Draw, column, name, row};
use crate::kit::{ButtonLook, button, icon};
use crate::theme::Theme;

/// The sign and the colour of a meaning, never the colour alone; what is quiet needs nobody, so it has no sign.
pub(super) fn tone_of(tone: ScreenTone, theme: &Theme) -> (Option<&'static str>, Hsla) {
    let colors = theme.colors;
    match tone {
        ScreenTone::Success => (Some("done"), colors.accent),
        ScreenTone::Warning => (Some("partial"), colors.job_partial_fg),
        ScreenTone::Error => (Some("error"), colors.danger),
        ScreenTone::Quiet => (None, colors.muted_fg),
        ScreenTone::Info => (Some("info"), colors.accent),
    }
}

fn owned(text: &WireText) -> String {
    text.to_string_lossy().into_owned()
}

impl Draw<'_, '_> {
    pub(super) fn plain(&self, text: &ScreenElementText) -> Div {
        let (colors, sizes) = (self.theme.colors, self.theme.sizes);
        let tone = text.tone.map(|tone| tone_of(tone, &self.theme));
        let is = |style| text.style == Some(style);
        row()
            .max_w(rems(44.0))
            .when(is(ScreenElementTextStyle::Quiet), |line| {
                line.text_color(colors.muted_fg)
            })
            .when(is(ScreenElementTextStyle::Strong), |line| {
                line.font_weight(FontWeight::BOLD)
            })
            .when_some(tone, |line, (sign, color)| {
                let sign = sign.map(|sign| icon(sign, sizes.inline_icon, color));
                line.text_color(color).children(sign)
            })
            .child(div().min_w_0().child(owned(&text.text)))
    }

    pub(super) fn notice(&self, tone: ScreenTone, text: String, buttons: Vec<AnyElement>) -> Div {
        let sizes = self.theme.sizes;
        let (sign, color) = tone_of(tone, &self.theme);
        row()
            .px_3()
            .py_1p5()
            .rounded(sizes.radius_md)
            .border_1()
            .border_color(color)
            .children(sign.map(|sign| icon(sign, sizes.icon, color)))
            .child(div().flex_1().min_w_0().child(text))
            .children(buttons)
    }

    /// What the app itself has to tell, until the user puts it away.
    pub(super) fn notices(&self) -> Vec<AnyElement> {
        let notices = self.model.screen_notices(self.screen).into_iter();
        let notices = notices.map(|(n, text)| {
            let spot = Spot::Notice(n);
            let id = gpui::SharedString::from(format!("notice {n}"));
            let label = self.text("screens.close");
            let look = ButtonLook::Plain;
            let close = button(id, label, look, self.has_focus(&spot), &self.theme);
            let close = close.on_click(self.on::<ClickEvent>(ScreenAct::Do(spot)));
            let buttons = vec![close.into_any_element()];
            let notice = self.notice(ScreenTone::Error, text, buttons);
            notice.into_any_element()
        });
        notices.collect()
    }

    pub(super) fn progress(&self, progress: &ScreenElementProgress) -> Div {
        let (colors, sizes) = (self.theme.colors, self.theme.sizes);
        let total = progress.total.filter(|total| *total > 0);
        let known = progress.done.zip(total);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_precision_loss,
            reason = "a share of a width"
        )]
        let share = known.map_or(0.0, |(done, total)| (done as f64 / total as f64) as f32);
        let count = match (known, progress.done) {
            (Some((done, total)), _) => {
                let text = self.text("screens.progress");
                let text = text.replace("{{done}}", &self.model.count(done));
                Some(text.replace("{{total}}", &self.model.count(total)))
            }
            (None, Some(done)) if done > 0 => Some(self.model.count(done)),
            _ => None,
        };
        let done = div().h_full().w(relative(share.clamp(0.0, 1.0)));
        let bar = div().h(px(6.0)).w_full().rounded(sizes.radius_sm);
        let line = row()
            .justify_between()
            .child(div().min_w_0().truncate().child(owned(&progress.label)))
            .children(count.map(|count| div().text_color(colors.muted_fg).child(count)));
        let cancel = progress.cancellable.then(|| {
            let act = ScreenAct::Do(Spot::Part(progress.id.clone()));
            let text = self.text("screens.cancel");
            let look = ButtonLook::Plain;
            let is_focused = self.has_part_focus(&progress.id);
            let id = name(&progress.id, "cancel");
            let cancel = button(id, text, look, is_focused, &self.theme);
            cancel.on_click(self.on::<ClickEvent>(act))
        });
        let bar = bar.bg(colors.hover_bg);
        let bar = bar.child(done.rounded(sizes.radius_sm).bg(colors.accent));
        row()
            .child(column().gap_1().flex_1().min_w_0().child(line).child(bar))
            .children(cancel)
    }

    pub(super) fn facts(&self, facts: &ScreenElementFacts) -> Div {
        let muted = || div().text_color(self.theme.colors.muted_fg);
        column().gap_1().children(facts.items.iter().map(|fact| {
            let was = fact
                .was
                .as_ref()
                .map(|was| muted().line_through().child(owned(was)));
            let info = fact.info.as_ref().map(|info| {
                let line = muted().text_size(self.theme.sizes.meta);
                line.child(owned(info))
            });
            let value = row().flex_wrap().children(was).child(owned(&fact.value));
            let value = div().flex_1().min_w_0().child(value).children(info);
            let term = muted().flex_none().w(rems(8.0)).child(owned(&fact.name));
            row().items_start().child(term).child(value)
        }))
    }

    pub(super) fn cards(&self, cards: &ScreenElementCards) -> impl IntoElement + use<> {
        let is_numbered = numbered_cards(&self.view.screen).as_ref() == Some(&cards.id);
        let is_focused = self.has_part_focus(&cards.id);
        let at = self.screen.card(&cards.id);
        let (colors, sizes) = (self.theme.colors, self.theme.sizes);
        let items = cards.items.iter().enumerate().map(|(index, card)| {
            let quiet = |text: String| div().text_color(colors.muted_fg).child(text);
            let open = ScreenAct::Open {
                id: cards.id.clone(),
                key: card.key.clone(),
            };
            let edge = if is_focused && index == at {
                colors.focus_ring
            } else if card.selected {
                colors.accent
            } else {
                colors.border
            };
            let title = div().min_w_0().font_weight(FontWeight::MEDIUM);
            let badge = card.badge.as_ref().map(|badge| {
                let badge = div().text_size(sizes.meta).child(owned(badge));
                badge
                    .px_1p5()
                    .rounded(sizes.radius_sm)
                    .bg(colors.accent_tint)
            });
            let number = (is_numbered && index < 9).then(|| quiet((index + 1).to_string()));
            let facts = card.facts.iter().flatten().map(owned).collect::<Vec<_>>();
            let facts = (!facts.is_empty()).then(|| quiet(facts.join(" · ")));
            let title = title.child(owned(&card.title));
            div()
                .id(name(&cards.id, card.key.to_string_lossy()))
                .role(Role::ListBoxOption)
                .aria_label(owned(&card.title))
                .aria_selected(card.selected)
                .when(!cards.disabled, |frame| {
                    frame.on_click(self.on::<ClickEvent>(open))
                })
                .p_2()
                .flex()
                .flex_col()
                .rounded(sizes.radius_md)
                .border_1()
                .border_color(edge)
                .when(card.selected, |frame| frame.bg(colors.accent_tint))
                .hover(move |style| style.bg(colors.hover_bg))
                .child(row().children(number).child(title).children(badge))
                .children(card.subtitle.as_ref().map(owned).map(quiet))
                .children(card.text.as_ref().map(owned).map(quiet))
                .children(facts)
        });
        div()
            .id(name(&cards.id, ""))
            .role(Role::ListBox)
            .aria_label(owned(&cards.label))
            .flex()
            .flex_col()
            .gap_1p5()
            .when(cards.disabled, |list| list.opacity(0.5))
            .children(items)
    }
}
