//! Draws a screen a plugin describes. What its parts are is in the app model; here is only how they look.

use fdash_app_model::screen::{Element, Screen, ScreenAction, ScreenButton, Tone};
use gpui::{
    AnyElement, ClickEvent, Context, Div, EventEmitter, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

mod fields;
mod rows;

use crate::kit::{ButtonLook, button, icon};
use crate::theme::Theme;

pub struct ScreenView {
    pub screen: Screen,
    theme: Theme,
}

impl EventEmitter<ScreenAction> for ScreenView {}

impl ScreenView {
    pub fn new(screen: Screen, theme: Theme) -> Self {
        Self { screen, theme }
    }

    fn all(&self, ids: &[String], cx: &Context<Self>) -> Vec<AnyElement> {
        ids.iter().filter_map(|id| self.one(id, cx)).collect()
    }

    fn one(&self, id: &str, cx: &Context<Self>) -> Option<AnyElement> {
        let Theme { colors, sizes } = self.theme;
        let element = match self.screen.element(id)? {
            Element::Group { children } => column().children(self.all(children, cx)),
            Element::Section {
                title,
                children,
                actions,
            } => column()
                .child(
                    row()
                        .child(
                            div()
                                .flex_1()
                                .font_weight(FontWeight::BOLD)
                                .child(title.clone()),
                        )
                        .children(self.all(actions, cx)),
                )
                .children(self.all(children, cx)),
            Element::Split {
                main,
                details,
                empty,
            } => self.split(main, details.as_ref(), empty.as_deref(), cx),
            Element::Toolbar { children } => row().flex_wrap().children(self.all(children, cx)),
            Element::Footer { children } => row()
                .justify_between()
                .pt_2()
                .border_t_1()
                .border_color(colors.border)
                .children(self.all(children, cx)),
            Element::Dialog { title, children } => column()
                .p_3()
                .rounded(sizes.radius_lg)
                .border_1()
                .border_color(colors.accent)
                .child(div().font_weight(FontWeight::BOLD).child(title.clone()))
                .children(self.all(children, cx)),
            Element::Text { text, .. } if text.is_empty() => return None,
            Element::Text {
                text,
                is_quiet,
                is_strong,
                tone,
            } => {
                let color = tone.map(|tone| self.tone(tone).1);
                div()
                    .when(*is_quiet, |line| line.text_color(colors.muted_fg))
                    .when(*is_strong, |line| line.font_weight(FontWeight::BOLD))
                    .when_some(color, gpui::Styled::text_color)
                    .child(text.clone())
            }
            Element::Banner {
                tone,
                text,
                children,
            } => {
                let (sign, color) = self.tone(*tone);
                row()
                    .px_3()
                    .py_2()
                    .rounded(sizes.radius_md)
                    .border_1()
                    .border_color(color)
                    .child(icon(sign, sizes.icon, color))
                    .child(div().flex_1().child(text.clone()))
                    .children(self.all(children, cx))
            }
            Element::Progress { label, share, .. } => self.progress(label, *share),
            Element::Button(view) => {
                let press = ScreenAction::Press {
                    id: id.to_owned(),
                    action: None,
                };
                self.button(id, view, press, cx)
            }
            Element::Link { label, .. } => div().text_color(colors.accent).child(label.clone()),
            Element::TextField {
                field,
                value,
                placeholder,
            } => {
                let is_empty = value.is_empty();
                let shown = if is_empty {
                    placeholder.clone().unwrap_or_default()
                } else {
                    value.clone()
                };
                let text = div()
                    .when(is_empty, |text| text.text_color(colors.muted_fg))
                    .child(shown);
                self.field(field, self.input(field).min_w(px(220.0)).child(text))
            }
            Element::Checkbox { field, value } => {
                let toggle = ScreenAction::Toggle {
                    id: id.to_owned(),
                    value: !value,
                };
                let mark = div()
                    .size(sizes.icon)
                    .rounded(sizes.radius_sm)
                    .border_1()
                    .border_color(colors.control_border);
                let mark = mark.when(*value, |mark| {
                    mark.bg(colors.accent)
                        .child(icon("done", sizes.inline_icon, colors.accent_fg))
                });
                let check = div()
                    .id(name(id))
                    .role(Role::CheckBox)
                    .aria_label(field.label.clone());
                let check = check
                    .on_click(Self::tells(toggle, cx))
                    .flex()
                    .items_center()
                    .gap_2();
                div().child(check.child(mark).child(field.label.clone()))
            }
            Element::Select {
                field,
                value,
                options,
            } => {
                let chosen = options.iter().find(|(key, _)| key == value);
                let chosen = chosen.map(|(_, label)| label.clone()).unwrap_or_default();
                let input = self.input(field).min_w(px(160.0)).justify_between();
                self.field(
                    field,
                    input
                        .child(chosen)
                        .child(icon("expand", sizes.inline_icon, colors.muted_fg)),
                )
            }
            Element::Filter { value, options, .. } => self.filter(id, value, options, cx),
            Element::Table(table) => self.table(id, table, cx),
            Element::Cards { label, items } => {
                let cards = items
                    .iter()
                    .map(|card| self.card(id, card, cx).into_any_element());
                column()
                    .child(div().font_weight(FontWeight::BOLD).child(label.clone()))
                    .children(cards)
            }
            Element::Facts { items } => {
                column().gap_1().children(items.iter().map(|(term, value)| {
                    let term = div()
                        .w(px(120.0))
                        .text_color(colors.muted_fg)
                        .child(term.clone());
                    row().child(term).child(value.clone())
                }))
            }
            Element::Unknown => return None,
        };
        Some(element.into_any_element())
    }

    fn tells(
        action: ScreenAction,
        cx: &Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static {
        cx.listener(move |_, _: &ClickEvent, _, cx| cx.emit(action.clone()))
    }

    /// The sign and the colour of a meaning: never the colour alone.
    fn tone(&self, tone: Tone) -> (&'static str, Hsla) {
        let colors = self.theme.colors;
        match tone {
            Tone::Info => ("info", colors.accent),
            Tone::Success => ("done", colors.accent),
            Tone::Warning => ("partial", colors.job_partial_fg),
            Tone::Error => ("error", colors.danger),
            Tone::Quiet => ("info", colors.muted_fg),
        }
    }

    /// Beside each other; a narrow window would need the details over the list.
    fn split(
        &self,
        main: &[String],
        details: Option<&(String, Vec<String>)>,
        empty: Option<&str>,
        cx: &Context<Self>,
    ) -> Div {
        let colors = self.theme.colors;
        let half = || column().w_1_2().min_w_0();
        let side = match (details, empty) {
            (Some((title, children)), _) => {
                let title = div()
                    .text_size(px(16.0))
                    .font_weight(FontWeight::BOLD)
                    .child(title.clone());
                Some(half().child(title).children(self.all(children, cx)))
            }
            (None, Some(empty)) => Some(half().text_color(colors.muted_fg).child(empty.to_owned())),
            (None, None) => None,
        };
        let side = side.map(|side| side.pl_3().border_l_1().border_color(colors.border));
        div()
            .flex_1()
            .flex()
            .gap_3()
            .child(half().flex_1().children(self.all(main, cx)))
            .children(side)
    }

    fn button(
        &self,
        id: &str,
        view: &ScreenButton,
        press: ScreenAction,
        cx: &Context<Self>,
    ) -> Div {
        let look = match (view.is_primary, view.is_danger) {
            (_, true) => ButtonLook::Danger,
            (true, _) => ButtonLook::Primary,
            _ => ButtonLook::Plain,
        };
        let text = if view.is_busy {
            format!("{} …", view.label)
        } else {
            view.label.clone()
        };
        let is_ready = view.is_ready();
        let body = button(name(id), text, look, false, &self.theme)
            .when(!is_ready, |button| button.opacity(0.5))
            .when(is_ready, |button| button.on_click(Self::tells(press, cx)));
        let error = view.error.clone();
        row()
            .child(body)
            .children(error.map(|error| div().text_color(self.theme.colors.danger).child(error)))
    }
}

fn column() -> Div {
    div().flex().flex_col().gap_2()
}

fn row() -> Div {
    div().flex().items_center().gap_2()
}

fn name(id: &str) -> SharedString {
    id.to_owned().into()
}

impl Render for ScreenView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Theme { colors, sizes } = self.theme;
        window.set_rem_size(sizes.font);
        div()
            .id("screen")
            .role(Role::Main)
            .size_full()
            .p_3()
            .flex()
            .flex_col()
            .gap_3()
            .overflow_y_scroll()
            .bg(colors.surface)
            .text_color(colors.fg)
            .text_size(sizes.font)
            .children(self.all(self.screen.root(), cx))
    }
}
