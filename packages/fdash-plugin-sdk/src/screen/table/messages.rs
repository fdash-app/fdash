//! Hands what the user did with a table to the handlers of the author, with the keys of the rows.
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use serde_json::Value;

use super::columns::Editing;
use super::lines::{Line, LineOf};
use super::options::{OfAll, OnFold, OnRow, OnRows, OnSome};
use super::rows::Selected;
use crate::screen::drawing::text;
use crate::screen::error::Error;
use crate::screen::ui::{OfRow, Spot};
use crate::screen::work::{CellWork, Paste, Work};

/// A table as it was described, for the messages about it. It holds no rows, as those are the author's to change.
pub(crate) struct Described<S, Item> {
    pub lines: Vec<Line<usize>>,
    pub all: Vec<(Rc<str>, Selected)>,
    pub columns: Vec<(String, Option<Editing<S, Item>>)>,
    /// By the key of their line, for those in view.
    pub buttons: HashMap<String, Vec<OfRow<S>>>,
    pub key: Box<dyn Fn(&Item) -> String>,
    pub rows_of: Option<OfAll<S, Item>>,
    pub on_select: Option<OnSome<S>>,
    pub on_open: Option<OnRow<S>>,
    pub on_cursor: Option<OnRow<S>>,
    pub on_collapse: Option<OnFold<S>>,
    pub on_edited: Option<OnRows<S>>,
}

/// Typed or pressed for something that is gone: that is said, not passed over.
fn gone<S: 'static>(typed: &str) -> Work<S> {
    Work::failed(Error::screen_changed(typed))
}

fn is_true(message: &Value, name: &str) -> bool {
    message.get(name) == Some(&Value::Bool(true))
}

pub(crate) fn listen<S: 'static, Item: 'static>(spot: &Spot<S>, table: Described<S, Item>) {
    let table = Rc::new(table);
    let on = |kind: &str, run: fn(&Described<S, Item>, &mut S, &Value) -> Work<S>| {
        let table = Rc::clone(&table);
        spot.listen(kind, move |state, message| run(&table, state, message));
    };
    if table.on_open.is_some() {
        on("open", |table, state, message| {
            table.on_row(state, message, table.on_open.as_ref())
        });
    }
    if table.on_cursor.is_some() {
        on("cursor", |table, state, message| {
            table.on_row(state, message, table.on_cursor.as_ref())
        });
    }
    on("collapse", Described::collapse);
    on("press", Described::press);
    if table.on_select.is_some() {
        on("select", Described::select);
    }
    if table.columns.iter().any(|(_, editing)| editing.is_some()) {
        on("edit", Described::edit);
        on("paste", Described::paste);
    }
}

impl<S: 'static, Item: 'static> Described<S, Item> {
    fn find(&self, key: &str) -> Option<&Line<usize>> {
        self.lines.iter().find(|line| *line.key == *key)
    }

    /// A row that is gone by now is passed over.
    fn on_row(&self, state: &mut S, message: &Value, handler: Option<&OnRow<S>>) -> Work<S> {
        let key = text(message, "row");
        match (self.find(key).map(|line| &line.of), handler) {
            (Some(LineOf::Row(_)), Some(handler)) => handler(state, key.to_owned()),
            _ => Work::NOTHING,
        }
    }

    fn collapse(&self, state: &mut S, message: &Value) -> Work<S> {
        let key = text(message, "row");
        let (Some(line), Some(handler)) = (self.find(key), &self.on_collapse) else {
            return Work::NOTHING;
        };
        let key = match &line.of {
            LineOf::Row(_) => key,
            LineOf::Group { .. } => key.strip_prefix("group:").unwrap_or(key),
        };
        handler(state, key.to_owned(), is_true(message, "collapsed"))
    }

    fn press(&self, state: &mut S, message: &Value) -> Work<S> {
        let (key, action) = (text(message, "row"), text(message, "action"));
        let own = self.buttons.get(key).into_iter().flatten();
        let button = own.into_iter().find(|button| button.name == action);
        let is_on = |button: &&OfRow<S>| button.says.get("disabled").is_none();
        let Some(button) = button.filter(is_on) else {
            return gone("");
        };
        let key = match self.find(key).map(|line| &line.of) {
            Some(LineOf::Group { .. }) => key.strip_prefix("group:").unwrap_or(key),
            _ => key,
        };
        let run = button.run.as_ref();
        run.map_or(Work::NOTHING, |run| run(state, key.to_owned()))
    }

    fn select(&self, state: &mut S, message: &Value) -> Work<S> {
        let Some(on_select) = &self.on_select else {
            return Work::NOTHING;
        };
        let row = message.get("row").and_then(Value::as_str);
        let chosen = match row {
            None => (0..self.all.len()).collect(),
            Some(row) => self.rows_from(row, message.get("to").and_then(Value::as_str)),
        };
        let keys = |places: &mut dyn Iterator<Item = usize>, is: fn(Selected) -> bool| {
            let rows = places.filter_map(|at| self.all.get(at));
            let able = rows.filter(|(_, selected)| is(*selected));
            able.map(|(key, _)| key.to_string()).collect::<Vec<_>>()
        };
        let mut before = Work::NOTHING;
        if is_true(message, "only") {
            let kept: HashSet<_> = chosen.iter().copied().collect();
            let mut others = (0..self.all.len()).filter(|at| !kept.contains(at));
            let others = keys(&mut others, |is| is == Selected::Yes);
            if !others.is_empty() {
                before = on_select(state, others, false);
            }
        }
        let chosen = keys(&mut chosen.into_iter(), |is| is != Selected::Never);
        if chosen.is_empty() {
            return before;
        }
        before.and(on_select(state, chosen, is_true(message, "selected")))
    }

    /// The rows from one line to another; a heading by itself, or a folded one, stands for the rows of its group.
    fn rows_from(&self, row: &str, to: Option<&str>) -> Vec<usize> {
        let place = |key: &str| self.lines.iter().position(|line| *line.key == *key);
        let Some(to) = to else {
            return match self.find(row).map(|line| &line.of) {
                Some(LineOf::Row(at)) => vec![*at],
                Some(LineOf::Group { rows, .. }) => rows.clone().collect(),
                None => vec![],
            };
        };
        let (Some(a), Some(b)) = (place(row), place(to)) else {
            return vec![];
        };
        let lines = self.lines.get(a.min(b)..=a.max(b)).unwrap_or_default();
        let rows = lines.iter().flat_map(|line| match &line.of {
            LineOf::Row(at) => *at..at + 1,
            LineOf::Group {
                rows,
                is_folded: true,
                ..
            } => rows.clone(),
            LineOf::Group { .. } => 0..0,
        });
        rows.collect()
    }

    /// Whether the column can be edited, and what does it.
    fn editing(&self, column: &str) -> Option<&Editing<S, Item>> {
        let mut columns = self.columns.iter();
        let (_, editing) = columns.find(|(name, _)| name == column)?;
        editing.as_ref()
    }

    fn edit(&self, state: &mut S, message: &Value) -> Work<S> {
        let typed = text(message, "value");
        let key = text(message, "row");
        let is_row = matches!(self.find(key).map(|line| &line.of), Some(LineOf::Row(_)));
        let editing = self.editing(text(message, "column")).filter(|_| is_row);
        let (Some(editing), Some(rows_of)) = (editing, self.rows_of) else {
            return gone(typed);
        };
        let mut rows = rows_of(state).iter_mut();
        let row = rows.find(|row| (self.key)(row) == key);
        let Some(row) = row.filter(|row| editing.can(row)) else {
            return gone(typed);
        };
        let edited = (editing.edit)(row, typed);
        let Some(on_edited) = self.on_edited.clone() else {
            return edited;
        };
        let key = key.to_owned();
        edited.then(state, move |state| on_edited(state, vec![key]))
    }

    fn paste(&self, state: &mut S, message: &Value) -> Work<S> {
        let list = |value: Option<&Value>| value.and_then(Value::as_array).cloned();
        let texts = |value: &Value| {
            let all = value.as_array().into_iter().flatten();
            let all = all.map(|one| one.as_str().unwrap_or_default().to_owned());
            all.collect::<Vec<_>>()
        };
        let columns = message.get("columns").map(texts).unwrap_or_default();
        let lines = list(message.get("lines")).unwrap_or_default();
        let lines: Vec<_> = lines.iter().map(texts).collect();
        let first = text(message, "row");
        let place = self.lines.iter().position(|line| *line.key == *first);
        let (Some(place), Some(rows_of)) = (place, self.rows_of) else {
            return gone("");
        };
        let pairs: Vec<(String, &Vec<String>)> = if is_true(message, "everySelected") {
            let all = self.all.iter();
            let selected = all.filter(|(_, is)| *is == Selected::Yes);
            let line = lines.first();
            selected
                .filter_map(|(key, _)| Some((key.to_string(), line?)))
                .collect()
        } else {
            let below = self.lines.iter().skip(place);
            let rows = below.filter(|line| matches!(line.of, LineOf::Row(_)));
            rows.zip(&lines)
                .map(|(row, line)| (row.key.to_string(), line))
                .collect()
        };
        let places: HashMap<_, _> = {
            let rows = rows_of(state).iter().enumerate();
            rows.map(|(at, row)| ((self.key)(row), at)).collect()
        };
        let mut cells = vec![];
        for (key, texts) in pairs {
            for (column, typed) in columns.iter().zip(texts) {
                let row = places.get(&key);
                let row = row.and_then(|at| rows_of(state).get_mut(*at));
                let editing = self.editing(column);
                let (Some(row), Some(editing)) = (row, editing) else {
                    continue;
                };
                if editing.can(row) {
                    cells.push(CellWork {
                        row: key.clone(),
                        column: column.clone(),
                        work: (editing.edit)(row, typed),
                    });
                }
            }
        }
        Work::pasted(Paste {
            table: text(message, "id").to_owned(),
            cells,
            done: self.on_edited.clone(),
        })
    }
}
