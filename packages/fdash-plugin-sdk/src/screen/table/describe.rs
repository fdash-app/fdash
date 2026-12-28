//! A table as it stands in a drawing: its element, and the rows in view.
use std::rc::Rc;

use serde_json::{Map, Value};

use super::columns::ColumnOf;
use super::lines::{GROUP, Heading, Line, Lines, Sorting};
use super::messages::{Described, listen};
use super::options::{Options, Selection};
use super::rows::{AnyRows, KeyOf, Row, Selected};
use crate::screen::drawing::{InView, Sort};
use crate::screen::ui::{OfRow, Spot};
use crate::screen::wire::{flag, object};

pub(crate) fn describe<'r>(spot: &mut Spot, rows: AnyRows<'r>, key: KeyOf, options: Options<'r>) {
    let known = Rc::clone(&spot.to.borrow().known);
    let sort = known.borrow().sort(&spot.id);
    let (found, all) = {
        let mut known = known.borrow_mut();
        let sorting = Sorting {
            options: &options,
            sort: sort.as_ref(),
            sorter: known.sorter(&spot.id),
        };
        Lines::new(rows, &key, sorting)
    };
    spot.add_object("table", element(&options, sort.as_ref(), &found));
    let label = &options.label;
    let names = options.columns.iter().map(|column| column.name.as_str());
    no_twice(spot, label, "columns", &names.collect::<Vec<_>>());
    let headings = found.groups.iter().map(|group| group.key.as_str());
    let keys = headings.chain(found.keys.iter().map(|key| &**key));
    no_twice(spot, label, "rows", &keys.collect::<Vec<_>>());

    let table = Table {
        found: &found,
        all: &all,
        options: &options,
        spot,
    };
    let (from, count) = known.borrow().window(&spot.id);
    let mut buttons = vec![];
    let mut in_view = vec![];
    for line in found.lines.iter().skip(from).take(count) {
        let own = table.buttons_of(*line);
        in_view.push(Rc::new(Value::Object(table.tell(*line, &own))));
        if !own.is_empty() {
            buttons.push((found.key(*line).to_owned(), own));
        }
    }
    // Pressed in a row that is not in view any more.
    let wanted = known.borrow().wanted.clone();
    if let Some((_, row)) = wanted.filter(|(table, _)| *table == spot.id)
        && !buttons.iter().any(|(known, _)| *known == row)
        && let Some(line) = found.find(&row)
    {
        buttons.push((row, table.buttons_of(line)));
    }
    let rows = InView {
        from,
        rows: in_view,
    };
    spot.to.borrow_mut().show_rows(&spot.id, rows);

    let is_selected = |row: &Row<'r>| match (&options.on_select, &options.selected) {
        (Some(_), Some(is)) => is(*row),
        _ => Selected::Never,
    };
    let selected = all.iter().map(is_selected).collect();
    let columns = options.columns.into_iter();
    let described = Described {
        lines: found,
        selected,
        columns: columns
            .map(|column| (column.name, column.editing))
            .collect(),
        buttons,
        key,
        rows_of: options.rows_of,
        on_select: options.on_select,
        on_open: options.on_open,
        on_cursor: options.on_cursor,
        on_collapse: options.on_collapse,
        on_edited: options.on_edited,
    };
    listen(spot, described);
}

fn element(options: &Options, sort: Option<&Sort>, found: &Lines) -> Map<String, Value> {
    let columns: Vec<_> = options.columns.iter().map(ColumnOf::tell).collect();
    // Where the plugin puts the cursor; a row that is not there moves nothing.
    let cursor = options.cursor.as_ref().and_then(|row| {
        let at = found.place(row)?;
        Some(object(vec![
            ("row", row.as_str().into()),
            ("at", at.into()),
        ]))
    });
    let (text, buttons) = (&options.empty_text, &options.empty_actions);
    let empty = options.empty.as_ref().map(|title| {
        if text.is_none() && buttons.is_none() {
            return title.as_str().into();
        }
        Value::Object(object(vec![
            ("title", title.as_str().into()),
            ("text", text.clone().into()),
            ("children", buttons.clone().into()),
        ]))
    });
    let selection = match options.selection {
        Some(Selection::Rows) => "rows".into(),
        _ => Value::Null,
    };
    object(vec![
        ("label", options.label.as_str().into()),
        ("columns", columns.into()),
        ("rowCount", found.lines.len().into()),
        ("selection", selection),
        ("menu", options.menu.clone().into()),
        ("sort", sort.map(Sort::tell).into()),
        ("empty", empty.into()),
        ("followsCursor", flag(options.on_cursor.is_some())),
        ("pictures", options.pictures.into()),
        ("cursor", cursor.into()),
    ])
}

/// What has the same key could not be told apart.
fn no_twice(spot: &Spot, label: &str, what: &str, keys: &[&str]) {
    if let Some(key) = twice(keys) {
        spot.fail(format!(
            "Two {what} of the table '{label}' have the key '{key}'; give each a `key` of its own"
        ));
    }
}

/// A key that stands there twice. It is asked of every row at every drawing, so it has a table of its own instead
/// of a `HashSet`.
fn twice<'k>(keys: &[&'k str]) -> Option<&'k str> {
    // At most half of the places are taken, each by the number of a key, counted from 1.
    let mut places = vec![0_usize; (keys.len() * 2).next_power_of_two()];
    let last = places.len() - 1;
    for (number, key) in (1..).zip(keys) {
        // FNV-1a.
        let hash = key.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
            (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
        });
        let mut at = usize::try_from(hash).unwrap_or_default() & last;
        while let Some(place) = places.get_mut(at) {
            if *place == 0 {
                *place = number;
                break;
            }
            if keys.get(*place - 1) == Some(key) {
                return Some(key);
            }
            at = (at + 1) & last;
        }
    }
    None
}

/// What the lines in view are told from.
struct Table<'t, 'r> {
    found: &'t Lines,
    all: &'t [Row<'r>],
    options: &'t Options<'r>,
    spot: &'t Spot,
}

impl<'r> Table<'_, 'r> {
    /// The buttons of a line with the names they have in it.
    fn buttons_of(&self, line: Line) -> Vec<OfRow> {
        let options = self.options;
        match line {
            Line::Row(at) => {
                let row = self.all.get(at).zip(options.actions.as_ref());
                row.map(|(row, actions)| actions(*row)).unwrap_or_default()
            }
            Line::Group(_) => {
                let key = self.found.key(line);
                let key = key.strip_prefix(GROUP).unwrap_or(key);
                let actions = options.group_actions.as_ref();
                actions.map(|actions| actions(key)).unwrap_or_default()
            }
        }
    }

    fn tell(&self, line: Line, own: &[OfRow]) -> Map<String, Value> {
        let names: Vec<_> = own.iter().map(|button| button.name.as_str()).collect();
        no_twice(self.spot, &self.options.label, "buttons of a row", &names);
        let key = self.found.key(line);
        let mut says = match line {
            Line::Row(at) => match self.all.get(at) {
                Some(row) => self.row(key, *row),
                None => Map::new(),
            },
            Line::Group(at) => match self.found.groups.get(at) {
                Some(group) => self.heading(group),
                None => Map::new(),
            },
        };
        says.insert("key".to_owned(), key.into());
        if !own.is_empty() {
            let actions: Vec<_> = own.iter().map(|button| self.action(key, button)).collect();
            says.insert("actions".to_owned(), actions.into());
        }
        says
    }

    fn action(&self, key: &str, OfRow { name, says, .. }: &OfRow) -> Value {
        let id = &self.spot.id;
        let to = self.spot.to.borrow();
        let identity = to.identity("button", name, id, true);
        let mut known = to.known.borrow_mut();
        let state = known.runs.press_state(&identity, id, Some(key), Some(name));
        let mut says = says.clone();
        for (name, value) in state {
            says.insert(name, value);
        }
        says.insert("id".to_owned(), name.as_str().into());
        says.into()
    }

    fn row(&self, key: &str, row: Row<'r>) -> Map<String, Value> {
        let options = self.options;
        let columns = options.columns.iter();
        let cells: Vec<Value> = columns.map(|column| self.cell(key, row, column)).collect();
        let picture = options.picture.as_ref().and_then(|of| of(row));
        let selected = options.selected.as_ref().map(|is| is(row));
        let opens = options.on_open.is_some() && options.opens.as_ref().is_none_or(|is| is(row));
        object(vec![
            ("cells", cells.into()),
            ("picture", picture.into()),
            ("selected", selected.and_then(Selected::tell).into()),
            ("level", options.level.as_ref().map(|of| of(row)).into()),
            (
                "collapsed",
                options.collapsed.as_ref().and_then(|is| is(row)).into(),
            ),
            ("opens", flag(opens)),
        ])
    }

    fn heading(&self, group: &Heading) -> Map<String, Value> {
        let rows = self.all.get(group.rows.clone()).unwrap_or_default();
        let selected = self.options.selected.as_ref();
        let selected = selected.map(|is| Selected::of_group(rows.iter().map(|row| is(*row))));
        let heading = object(vec![
            ("text", group.title.as_str().into()),
            ("info", group.info.clone().into()),
        ]);
        object(vec![
            ("cells", vec![Value::Object(heading)].into()),
            ("heading", true.into()),
            ("selected", selected.and_then(Selected::tell).into()),
            ("collapsed", group.collapsed.into()),
        ])
    }

    fn cell(&self, key: &str, row: Row<'r>, column: &ColumnOf<'r>) -> Value {
        let cell = (column.cell)(row);
        let editing = column.editing.as_ref();
        let is_fixed = editing.is_some_and(|editing| !editing.can(row));
        let id = &self.spot.id;
        let to = self.spot.to.borrow();
        let identity = to.identity("field", &column.name, id, true);
        let mut known = to.known.borrow_mut();
        let refused = known
            .runs
            .refusal(&identity, cell.text(), id, Some(key), Some(&column.name));
        cell.tell(refused, is_fixed)
    }
}

#[cfg(test)]
mod tests {
    use super::twice;

    #[test]
    fn finds_what_stands_there_twice() {
        assert_eq!(twice(&[]), None);
        assert_eq!(twice(&["a"]), None);
        assert_eq!(twice(&["a", "b", "a", "b"]), Some("a"));
        let mut keys: Vec<String> = (0..5000).map(|at| at.to_string()).collect();
        let texts = |keys: &[String]| {
            twice(&keys.iter().map(String::as_str).collect::<Vec<_>>()).map(str::to_owned)
        };
        assert_eq!(texts(&keys), None);
        keys.push("4321".to_owned());
        assert_eq!(texts(&keys).as_deref(), Some("4321"));
    }
}
