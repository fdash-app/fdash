//! What a panel shows of a described screen. The parts of the screen are drawn from its description; here are the words
//! around it and the field in use.

use fdash_contracts::ScreenElement;
use fdash_screen_model::arrange::TableRoom;
use fdash_screen_model::client::Phase;
use fdash_screen_model::drawn::{RowView, news_text, problem_text, problems_of, row_view};
use fdash_screen_model::{At, DraftValue, Id};

use super::{BodyView, EditedText, ScreenPhase};
use crate::app::{App, shown_value};
use crate::screen_tab::{LiveScreen, Spot};
use crate::tab::{Tab, TabId};
use crate::workspace::Side;

impl App {
    /// The words of fdash, as the shared part asks for them.
    pub(crate) fn say(&self) -> impl Fn(&str, &[(&str, &str)]) -> String {
        |key, values| self.texts.fill(key, values)
    }

    pub(crate) fn screen_body(&self, tab: &Tab) -> Option<BodyView> {
        let screen = self.live_screen(&tab.id)?;
        Some(BodyView::Screen(match screen.client.phase() {
            Phase::Ended(error) => ScreenPhase::Ended {
                text: self.texts.get("screens.ended"),
                detail: error.message.to_string_lossy().into_owned(),
                retry: self.texts.get("screens.retry"),
            },
            Phase::Opening => ScreenPhase::Opening(self.texts.get("screens.opening")),
            Phase::Open => ScreenPhase::Open,
        }))
    }

    /// The screen a panel shows.
    pub fn screen(&self, side: Side) -> Option<&LiveScreen> {
        self.live_screen(&self.workspace.panel(side).active().id)
    }

    /// Every table the user was in, by its tab, with the row of its cursor and how often a key asked to see it.
    pub fn screen_tables(&self) -> Vec<((TabId, Id), i64, u64)> {
        let screens = self.screens.iter().filter(|screen| !screen.is_closing);
        let tables = screens.flat_map(|screen| {
            let view = screen.client.view();
            screen.tables.iter().filter_map(move |(id, hold)| {
                let (at, _) = hold.hands.cursor(view?);
                let key = (screen.tab.clone(), id.clone());
                Some((key, at, hold.hands.cursor_asked()))
            })
        });
        tables.collect()
    }

    /// A row of a table with what the user typed in it; `None`: it is not known yet.
    pub fn screen_row(
        &self,
        screen: &LiveScreen,
        table: &Id,
        at: i64,
        room: &TableRoom,
    ) -> Option<RowView> {
        let say = self.say();
        row_view(screen.client.view()?, table, at, room, &say)
    }

    /// A number as it is written in a sentence.
    pub fn count(&self, count: u64) -> String {
        let digits = count.to_string();
        let first = digits.len() % 3;
        let mut text = String::new();
        for (at, digit) in digits.chars().enumerate() {
            if at > 0 && at % 3 == first {
                text.push(',');
            }
            text.push(digit);
        }
        text
    }

    /// The name of the plugin a screen is of.
    pub fn screen_plugin(&self, screen: &LiveScreen) -> String {
        let name = screen.option.plugin_name.as_str();
        self.texts.fill("screens.dialogOf", &[("plugin", name)])
    }

    /// What fdash itself has to tell above a screen, by the numbers of the notices.
    pub fn screen_notices(&self, screen: &LiveScreen) -> Vec<(u64, String)> {
        let view = screen.client.view().into_iter();
        let notices = view.flat_map(|view| view.notices.list());
        let say = self.say();
        let text = |one| {
            let n = fdash_screen_model::number_of(one);
            (n, news_text(one, &say))
        };
        notices.map(text).collect()
    }

    /// Why what stands in a field is not taken: what fdash knows itself, else what the plugin says.
    pub fn field_problem(&self, screen: &LiveScreen, id: &Id) -> Option<String> {
        let view = screen.client.view()?;
        let draft = view.drafts.get(&At::Field(id.clone()));
        if let Some(problem) = draft.and_then(|draft| draft.problem.as_ref()) {
            let say = self.say();
            return Some(problem_text(problem, &say));
        }
        let error = match view.screen.elements.get(id)? {
            ScreenElement::TextField(field) => &field.error,
            ScreenElement::Checkbox(field) => &field.error,
            ScreenElement::Select(field) => &field.error,
            _ => return None,
        };
        let error = error.as_ref()?;
        Some(error.to_string_lossy().into_owned())
    }

    /// What is wrong in the row of the cursor, the cell of the cursor first.
    pub fn row_problem(&self, screen: &LiveScreen, table: &Id) -> Option<String> {
        let view = screen.client.view()?;
        let element = view.screen.elements.table(table)?;
        let say = self.say();
        let titled = |column: usize, problem: String| {
            let title = element
                .columns
                .get(column)
                .map(|one| one.title.to_string_lossy());
            format!("{}: {problem}", title.unwrap_or_default())
        };
        if let Some(editor) = screen.editor(table)
            && let Some(problem) = &editor.problem
        {
            return Some(titled(editor.edit.column, problem_text(problem, &say)));
        }
        let (at, column) = screen.hands(table)?.cursor(view);
        let row = view.screen.row(table, at)?;
        let mut wrong = problems_of(element, row, &view.drafts, &say);
        wrong.sort_by_key(|(at, _)| Some(*at) != column);
        let (column, problem) = wrong.into_iter().next()?;
        Some(titled(column, problem))
    }

    /// The text field or the cell in use in a tab's screen.
    pub(super) fn screen_text(&self, tab: &TabId) -> Option<EditedText> {
        let screen = self.live_screen(tab)?;
        let Some(Spot::Part(id)) = &screen.focus else {
            return None;
        };
        let name = id.to_string_lossy();
        if let Some(editor) = screen.editor(id) {
            let edit = editor.edit;
            let text = edit.value.to_string_lossy().into_owned();
            let begin = if edit.selects_all { 0 } else { text.len() };
            let (row, column) = (edit.row.to_string_lossy(), edit.column);
            return Some(EditedText {
                key: format!("{tab} {name} {row} {column}"),
                label: edit.title.to_string_lossy().into_owned(),
                selected: begin..text.len(),
                text,
                is_focused: true,
                is_multiline: false,
            });
        }
        let view = screen.client.view()?;
        let ScreenElement::TextField(field) = view.screen.elements.get(id)? else {
            return None;
        };
        let Some(DraftValue::Text(value)) = shown_value(view, id) else {
            return None;
        };
        let text = value.to_string_lossy().into_owned();
        let draft = view.drafts.get(&At::Field(id.clone()));
        let caret = draft.and_then(|draft| draft.caret);
        let caret = caret.map_or(text.len(), |units| byte_of(&text, units));
        Some(EditedText {
            key: format!("{tab} {name}"),
            label: field.label.to_string_lossy().into_owned(),
            selected: caret..caret,
            text,
            is_focused: true,
            is_multiline: field.multiline,
        })
    }
}

/// Where a place counted in UTF-16 units is in bytes.
fn byte_of(text: &str, units: usize) -> usize {
    let mut left = units;
    let mut places = text.char_indices();
    let at = places.find(|(_, one)| {
        let is_here = left == 0;
        left = left.saturating_sub(one.len_utf16());
        is_here
    });
    at.map_or(text.len(), |(at, _)| at)
}
