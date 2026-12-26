//! A screen a plugin describes (ADR-0050 of the branch `feat/described-screens`): what it consists of now, kept in line
//! by updates, and the messages for what the user does in it. A drawing walks it from [`Screen::root`].

mod element;
mod read;

use std::collections::{BTreeMap, HashMap};

use fdash_json::{Json, WireText, from_integer};

pub use element::{
    Card, Cell, Column, Element, FilterOption, ScreenButton, ScreenField, Table, TableRow, Tone,
};
use read::{Reader, element, row};

const ROOT: &str = "root";

#[derive(Debug, Clone, Default)]
pub struct Screen {
    elements: HashMap<String, Element>,
    /// By table and place; only some of a long table are here.
    rows: HashMap<String, BTreeMap<usize, TableRow>>,
    version: u64,
    /// The number of the last message to the plugin.
    last: i64,
}

/// What the user did in a screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenAction {
    /// A button, or an action of a row.
    Press {
        id: String,
        action: Option<(String, String)>,
    },
    Change {
        id: String,
        value: String,
    },
    Toggle {
        id: String,
        value: bool,
    },
    /// A row or a card.
    Open {
        id: String,
        row: String,
    },
    Cursor {
        id: String,
        row: String,
    },
    Dismiss {
        id: String,
    },
}

/// An update was lost, so the screen has to be described again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpdateLost;

impl Screen {
    /// Takes in what changed, in the order of the contract: elements, removed ones, rows.
    pub fn apply(&mut self, update: &Json) -> Result<(), UpdateLost> {
        let update = Reader(update);
        let version = update.whole_number("version").unwrap_or_default();
        if update.is_true("whole") {
            self.elements.clear();
            self.rows.clear();
        } else if version != self.version + 1 {
            return Err(UpdateLost);
        }
        self.version = version;
        for (id, element) in update.list("elements").filter_map(element) {
            self.elements.insert(id, element);
        }
        for id in update.texts("removed") {
            self.elements.remove(&id);
            self.rows.remove(&id);
        }
        for part in update.list("rows") {
            let from = part.count("from");
            let places = self.rows.entry(part.text("table")).or_default();
            places.extend((from..).zip(part.list("rows").map(row)));
        }
        for (id, rows) in &mut self.rows {
            let count = match self.elements.get(id) {
                Some(Element::Table(table)) => table.row_count,
                _ => 0,
            };
            rows.retain(|place, _| *place < count);
        }
        Ok(())
    }

    /// The ids of what the screen shows, from top to bottom.
    pub fn root(&self) -> &[String] {
        match self.elements.get(ROOT) {
            Some(Element::Group { children }) => children,
            _ => &[],
        }
    }

    pub fn element(&self, id: &str) -> Option<&Element> {
        self.elements.get(id)
    }

    /// The rows of a table that are known, with their places.
    pub fn rows(&self, table: &str) -> impl Iterator<Item = (usize, &TableRow)> {
        let rows = self.rows.get(table).into_iter().flatten();
        rows.map(|(place, row)| (*place, row))
    }

    /// The message that tells the plugin of `action`; `None` when it does not count now.
    pub fn message(&mut self, action: &ScreenAction) -> Option<Json> {
        if !self.counts(action) {
            return None;
        }
        self.last += 1;
        let text = |text: &str| Json::from(text.to_owned());
        let (kind, id, rest) = match action {
            ScreenAction::Press { id, action: None } => ("press", id, Vec::new()),
            ScreenAction::Press {
                id,
                action: Some((row, action)),
            } => (
                "press",
                id,
                vec![("row", text(row)), ("action", text(action))],
            ),
            ScreenAction::Change { id, value } => ("change", id, vec![("value", text(value))]),
            ScreenAction::Toggle { id, value } => {
                ("change", id, vec![("value", Json::Bool(*value))])
            }
            ScreenAction::Open { id, row } => ("open", id, vec![("row", text(row))]),
            ScreenAction::Cursor { id, row } => ("cursor", id, vec![("row", text(row))]),
            ScreenAction::Dismiss { id } => ("dismiss", id, Vec::new()),
        };
        let seen = i64::try_from(self.version).unwrap_or_default();
        let fields = [
            ("type", text(kind)),
            ("n", Json::Number(from_integer(self.last))),
            ("id", text(id)),
            ("seen", Json::Number(from_integer(seen))),
        ];
        let fields = fields.into_iter().chain(rest);
        Some(Json::Object(
            fields
                .map(|(name, value)| (WireText::from(name), value))
                .collect(),
        ))
    }

    fn counts(&self, action: &ScreenAction) -> bool {
        match action {
            ScreenAction::Press { id, action: None } => match self.element(id) {
                Some(Element::Button(button)) => button.is_ready(),
                other => other.is_some(),
            },
            ScreenAction::Press {
                id,
                action: Some((key, action)),
            } => {
                let mut rows = self.rows(id).filter(|(_, row)| row.key == *key);
                rows.any(|(_, row)| {
                    row.actions
                        .iter()
                        .any(|(id, button)| id == action && button.is_ready())
                })
            }
            ScreenAction::Change { id, .. }
            | ScreenAction::Toggle { id, .. }
            | ScreenAction::Open { id, .. }
            | ScreenAction::Cursor { id, .. }
            | ScreenAction::Dismiss { id } => self.elements.contains_key(id),
        }
    }
}
