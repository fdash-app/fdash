//! Hands what the user did with a table to the handlers of the author, with the keys of the rows.
use std::any::Any;
use std::rc::Rc;

use serde_json::{Map, Value};

use super::columns::Editing;
use super::lines::{GROUP, Line, Lines};
use super::options::RowsOf;
use super::rows::{KeyOf, Selected};
use crate::screen::drawing::text;
use crate::screen::error::Error;
use crate::screen::ui::{OfRow, Spot};
use crate::screen::work::{AnyWork, CellWork, Hears, Paste};

/// A table as it was described, for the messages about it. It holds no rows, as those are the author's to change.
pub(crate) struct Described {
    pub lines: Lines,
    /// Of all rows in the order of the author.
    pub selected: Vec<Selected>,
    pub columns: Vec<(String, Option<Editing>)>,
    /// By the key of their line, for those in view.
    pub buttons: Vec<(String, Vec<OfRow>)>,
    pub key: KeyOf,
    pub rows_of: Option<RowsOf>,
    pub on_select: Option<Hears<(Vec<String>, bool)>>,
    pub on_open: Option<Hears<String>>,
    pub on_cursor: Option<Hears<String>>,
    pub on_collapse: Option<Hears<(String, bool)>>,
    pub on_edited: Option<Hears<Vec<String>>>,
}

/// Typed or pressed for something that is gone: that is said, not passed over.
fn gone(typed: &str) -> AnyWork {
    AnyWork::Failed(Error::screen_changed(typed))
}

fn is_true(message: &Value, name: &str) -> bool {
    message.get(name) == Some(&Value::Bool(true))
}

fn texts(list: &Value) -> Vec<String> {
    let all = list.as_array().into_iter().flatten();
    all.map(|one| one.as_str().unwrap_or_default().to_owned())
        .collect()
}

/// The key that the author gave.
fn own_key(line: Option<Line>, key: &str) -> &str {
    match line {
        Some(Line::Group(_)) => key.strip_prefix(GROUP).unwrap_or(key),
        _ => key,
    }
}

type Hear = fn(&Described, &mut dyn Any, &Value) -> AnyWork;

pub(crate) fn listen(spot: &Spot, table: Described) {
    let table = Rc::new(table);
    let is_edited = table.columns.iter().any(|(_, editing)| editing.is_some());
    let all: [(&str, bool, Hear); 7] = [
        ("open", table.on_open.is_some(), Described::open),
        ("cursor", table.on_cursor.is_some(), Described::cursor),
        ("collapse", true, Described::collapse),
        ("press", true, Described::press),
        ("select", table.on_select.is_some(), Described::select),
        ("edit", is_edited, Described::edit),
        ("paste", is_edited, Described::paste),
    ];
    for (kind, _, hear) in all.into_iter().filter(|(_, is_heard, _)| *is_heard) {
        let table = Rc::clone(&table);
        let listener = move |state: &mut dyn Any, message: &Value| hear(&table, state, message);
        spot.listen_any(kind, Rc::new(listener));
    }
}

impl Described {
    fn open(&self, state: &mut dyn Any, message: &Value) -> AnyWork {
        self.on_row(state, message, self.on_open.as_ref())
    }

    fn cursor(&self, state: &mut dyn Any, message: &Value) -> AnyWork {
        self.on_row(state, message, self.on_cursor.as_ref())
    }

    /// A row that is gone by now is passed over.
    fn on_row(
        &self,
        state: &mut dyn Any,
        message: &Value,
        handler: Option<&Hears<String>>,
    ) -> AnyWork {
        let key = text(message, "row");
        match (self.lines.find(key), handler) {
            (Some(Line::Row(_)), Some(handler)) => handler(state, key.to_owned()),
            _ => AnyWork::Nothing,
        }
    }

    fn collapse(&self, state: &mut dyn Any, message: &Value) -> AnyWork {
        let key = text(message, "row");
        let line = self.lines.find(key);
        match (&line, &self.on_collapse) {
            (Some(_), Some(handler)) => {
                let key = own_key(line, key).to_owned();
                handler(state, (key, is_true(message, "collapsed")))
            }
            _ => AnyWork::Nothing,
        }
    }

    fn press(&self, state: &mut dyn Any, message: &Value) -> AnyWork {
        let (key, action) = (text(message, "row"), text(message, "action"));
        let own = self.buttons.iter().find(|(known, _)| known == key);
        let mut own = own.into_iter().flat_map(|(_, own)| own);
        let button = own.find(|button| button.name == action);
        let Some(button) = button.filter(|button| !button.says.contains_key("disabled")) else {
            return gone("");
        };
        let key = own_key(self.lines.find(key), key);
        let run = button.run.as_ref();
        run.map_or(AnyWork::Nothing, |run| run(state, key.to_owned()))
    }

    fn select(&self, state: &mut dyn Any, message: &Value) -> AnyWork {
        let Some(on_select) = &self.on_select else {
            return AnyWork::Nothing;
        };
        let row = message.get("row").and_then(Value::as_str);
        let chosen = match row {
            None => (0..self.selected.len()).collect(),
            Some(row) => self.rows_from(row, message.get("to").and_then(Value::as_str)),
        };
        let mut before = AnyWork::Nothing;
        if is_true(message, "only") {
            let mut is_kept = vec![false; self.selected.len()];
            for at in &chosen {
                if let Some(is_kept) = is_kept.get_mut(*at) {
                    *is_kept = true;
                }
            }
            let mut others = vec![];
            let rows = self.lines.keys.iter().zip(&self.selected);
            for ((key, is), is_kept) in rows.zip(is_kept) {
                if *is == Selected::Yes && !is_kept {
                    others.push(key.to_string());
                }
            }
            if !others.is_empty() {
                before = on_select(state, (others, false));
            }
        }
        let mut keys = vec![];
        for at in chosen {
            if let (Some(key), Some(is)) = (self.lines.keys.get(at), self.selected.get(at))
                && *is != Selected::Never
            {
                keys.push(key.to_string());
            }
        }
        if keys.is_empty() {
            return before;
        }
        before.and(on_select(state, (keys, is_true(message, "selected"))))
    }

    /// The rows from one line to another; a heading by itself, or a folded one, stands for the rows of its group.
    fn rows_from(&self, row: &str, to: Option<&str>) -> Vec<usize> {
        let of_group = |at: usize| self.lines.groups.get(at);
        let Some(to) = to else {
            return match self.lines.find(row) {
                Some(Line::Row(at)) => vec![at],
                Some(Line::Group(at)) => {
                    let group = of_group(at);
                    group.map_or(0..0, |group| group.rows.clone()).collect()
                }
                None => vec![],
            };
        };
        let (Some(a), Some(b)) = (self.lines.place(row), self.lines.place(to)) else {
            return vec![];
        };
        let lines = self.lines.lines.get(a.min(b)..=a.max(b));
        let mut rows = vec![];
        for line in lines.unwrap_or_default() {
            match line {
                Line::Row(at) => rows.push(*at),
                Line::Group(at) => {
                    let folded = of_group(*at).filter(|group| group.is_folded());
                    rows.extend(folded.map_or(0..0, |group| group.rows.clone()));
                }
            }
        }
        rows
    }

    /// Writes into the cell of a row, given by its place in the screen; nothing when it cannot be edited.
    fn write(
        &self,
        state: &mut dyn Any,
        place: usize,
        column: &str,
        typed: &str,
    ) -> Option<AnyWork> {
        let mut columns = self.columns.iter();
        let (_, editing) = columns.find(|(name, _)| name == column)?;
        let editing = editing.as_ref()?;
        let row = self.rows_of.as_ref()?(state, place)?;
        editing.can(row).then(|| (editing.edit)(row, typed))
    }

    /// The key of the row that the screen has at a place by now.
    fn key_at(&self, state: &mut dyn Any, place: usize) -> Option<String> {
        let row = self.rows_of.as_ref()?(state, place)?;
        Some((self.key)(row))
    }

    fn edit(&self, state: &mut dyn Any, message: &Value) -> AnyWork {
        let typed = text(message, "value");
        let key = text(message, "row");
        if !matches!(self.lines.find(key), Some(Line::Row(_))) {
            return gone(typed);
        }
        let mut place = 0;
        let edited = loop {
            match self.key_at(state, place) {
                None => return gone(typed),
                Some(own) if own == key => {
                    break self.write(state, place, text(message, "column"), typed);
                }
                Some(_) => place += 1,
            }
        };
        let Some(edited) = edited else {
            return gone(typed);
        };
        let Some(on_edited) = self.on_edited.clone() else {
            return edited;
        };
        let key = key.to_owned();
        edited.then(state, Box::new(move |state| on_edited(state, vec![key])))
    }

    fn paste(&self, state: &mut dyn Any, message: &Value) -> AnyWork {
        let columns = message.get("columns").map(texts).unwrap_or_default();
        let lines = message.get("lines").and_then(Value::as_array);
        let lines: Vec<_> = lines.into_iter().flatten().map(texts).collect();
        let first = self.lines.place(text(message, "row"));
        let Some(first) = first.filter(|_| self.rows_of.is_some()) else {
            return gone("");
        };
        let mut pairs: Vec<(&str, &Vec<String>)> = vec![];
        if is_true(message, "everySelected") {
            for (key, is) in self.lines.keys.iter().zip(&self.selected) {
                if let (Selected::Yes, Some(line)) = (is, lines.first()) {
                    pairs.push((key, line));
                }
            }
        } else {
            let below = self.lines.lines.iter().skip(first);
            let rows = below.filter(|line| matches!(line, Line::Row(_)));
            pairs.extend(rows.map(|line| self.lines.key(*line)).zip(&lines));
        }
        // An object of the wire, as every other kind of map is more code.
        let mut places = Map::new();
        let mut place = 0_usize;
        while let Some(key) = self.key_at(state, place) {
            places.insert(key, place.into());
            place += 1;
        }
        let mut cells = vec![];
        for (key, texts) in pairs {
            let place = places.get(key).and_then(Value::as_u64);
            let Some(place) = place.and_then(|place| usize::try_from(place).ok()) else {
                continue;
            };
            for (column, typed) in columns.iter().zip(texts) {
                if let Some(work) = self.write(state, place, column, typed) {
                    cells.push(CellWork {
                        row: key.to_owned(),
                        column: column.clone(),
                        work,
                    });
                }
            }
        }
        AnyWork::Paste(Paste {
            table: text(message, "id").to_owned(),
            cells,
            done: self.on_edited.clone(),
        })
    }
}
