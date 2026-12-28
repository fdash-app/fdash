//! A table as it stands in a drawing: its element, and the rows in view.
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use serde_json::{Map, Value, json};

use super::lines::{Line, LineOf, Lines, Sorting};
use super::messages::{Described, listen};
use super::options::{OfAll, Options, Selection};
use super::rows::{Rows, Selected};
use crate::screen::drawing::{InView, Sort};
use crate::screen::ui::{OfRow, RowButtons, Spot, extend};

pub(crate) fn describe<'r, S: 'static, Item: 'static, K: ToString + ?Sized + 'static>(
    spot: &mut Spot<S>,
    rows: Rows<'r, Item>,
    key: fn(&Item) -> &K,
    rows_of: Option<OfAll<S, Item>>,
    options: Options<'r, S, Item>,
) {
    let known = Rc::clone(&spot.to.borrow().known);
    let sort = known.borrow().sort(&spot.id);
    let found = {
        let mut known = known.borrow_mut();
        let sorting = Sorting {
            options: &options,
            sort: sort.as_ref(),
            sorter: known.sorter(&spot.id),
        };
        Lines::new(rows, |row| key(row).to_string().into(), sorting)
    };
    let element = element(&options, sort.as_ref(), &found.lines);
    spot.add("table", element);
    let names = options.columns.iter().map(|column| column.name.as_str());
    no_twice(spot, &options.label, "columns", names);
    let keys = found.lines.iter().map(|line| &*line.key);
    no_twice(spot, &options.label, "rows", keys);

    let (from, count) = known.borrow().window(&spot.id);
    let mut buttons = HashMap::new();
    let in_view = found.lines.iter().skip(from).take(count).map(|line| {
        let own = found.buttons_of(line, &options);
        let told = found.tell(line, spot, &options, &own);
        buttons.insert(line.key.to_string(), own);
        Rc::new(told)
    });
    let rows = in_view.collect();
    // Pressed in a row that is not in view any more.
    let wanted = known.borrow().wanted.clone();
    if let Some((_, row)) = wanted.filter(|(table, _)| *table == spot.id)
        && let Some(line) = found.lines.iter().find(|line| *line.key == *row)
    {
        let own = found.buttons_of(line, &options);
        buttons.entry(row).or_insert(own);
    }
    let mut to = spot.to.borrow_mut();
    to.tables.insert(spot.id.clone(), InView { from, rows });
    drop(to);

    let is_selected = |row| match (&options.on_select, &options.selected) {
        (Some(_), Some(is)) => is(row),
        _ => Selected::Never,
    };
    let all = found.all.into_iter();
    let all = all.map(|(key, row)| (key, is_selected(row))).collect();
    let lines = found.lines.into_iter().map(|Line { key, of }| Line {
        key,
        of: match of {
            LineOf::Row((at, _)) => LineOf::Row(at),
            LineOf::Group {
                rows,
                is_folded,
                at,
            } => LineOf::Group {
                rows,
                is_folded,
                at,
            },
        },
    });
    let columns = options.columns.into_iter();
    let described = Described {
        lines: lines.collect(),
        all,
        columns: columns
            .map(|column| (column.name, column.editing))
            .collect(),
        buttons,
        key: Box::new(move |row: &Item| key(row).to_string()),
        rows_of,
        on_select: options.on_select,
        on_open: options.on_open,
        on_cursor: options.on_cursor,
        on_collapse: options.on_collapse,
        on_edited: options.on_edited,
    };
    listen(spot, described);
}

/// Without the properties that have no value: the wire has none for them.
fn defined<const N: usize>(says: [(&str, Option<Value>); N]) -> Map<String, Value> {
    let says = says.into_iter();
    says.filter_map(|(name, value)| Some((name.to_owned(), value?)))
        .collect()
}

fn flag(is_on: bool) -> Option<Value> {
    is_on.then_some(Value::Bool(true))
}

fn element<S, Item>(
    options: &Options<'_, S, Item>,
    sort: Option<&Sort>,
    lines: &[Line<(usize, &Item)>],
) -> Value {
    let columns: Vec<_> = options.columns.iter().map(|column| column.tell()).collect();
    // Where the plugin puts the cursor; a row that is not there moves nothing.
    let cursor = options.cursor.as_ref().and_then(|row| {
        let at = lines.iter().position(|line| *line.key == **row)?;
        Some(json!({ "row": row, "at": at }))
    });
    let (text, buttons) = (&options.empty_text, &options.empty_actions);
    let empty = options.empty.as_ref().map(|title| {
        if text.is_none() && buttons.is_none() {
            return title.clone();
        }
        let more = [
            ("title", Some(title.clone())),
            ("text", text.clone()),
            ("children", buttons.as_ref().map(|ids| json!(ids))),
        ];
        defined(more).into()
    });
    let says = [
        ("label", Some(json!(options.label))),
        ("columns", Some(columns.into())),
        ("rowCount", Some(lines.len().into())),
        (
            "selection",
            (options.selection == Some(Selection::Rows)).then(|| "rows".into()),
        ),
        ("menu", options.menu.as_ref().map(|ids| json!(ids))),
        ("sort", sort.map(Sort::tell)),
        ("empty", empty),
        ("followsCursor", flag(options.on_cursor.is_some())),
        ("pictures", options.pictures.map(Value::from)),
        ("cursor", cursor),
    ];
    defined(says).into()
}

/// What has the same key could not be told apart.
fn no_twice<'k, S: 'static>(
    spot: &Spot<S>,
    label: &str,
    what: &str,
    keys: impl Iterator<Item = &'k str>,
) {
    let mut known = HashSet::new();
    for key in keys {
        if !known.insert(key) {
            spot.fail(format!(
                "Two {what} of the table '{label}' have the key '{key}'; give each a `key` of its own"
            ));
            return;
        }
    }
}

impl<'r, Item: 'static> Lines<'r, Item> {
    /// The buttons of a line with the names they have in it.
    fn buttons_of<S: 'static>(
        &self,
        line: &Line<(usize, &'r Item)>,
        options: &Options<'r, S, Item>,
    ) -> Vec<OfRow<S>> {
        let mut buttons = RowButtons::new();
        match &line.of {
            LineOf::Row((_, row)) => {
                if let Some(actions) = &options.actions {
                    actions(&mut buttons, row);
                }
            }
            LineOf::Group { at, .. } => {
                if let (Some(actions), Some(group)) = (&options.group_actions, self.groups.get(*at))
                {
                    actions(&mut buttons, &group.key);
                }
            }
        }
        buttons.end()
    }

    fn tell<S: 'static>(
        &self,
        line: &Line<(usize, &'r Item)>,
        spot: &Spot<S>,
        options: &Options<'r, S, Item>,
        own: &[OfRow<S>],
    ) -> Value {
        let names = own.iter().map(|button| button.name.as_str());
        no_twice(spot, &options.label, "buttons of a row", names);
        let actions = own.iter().map(|OfRow { name, says, .. }| {
            let to = spot.to.borrow();
            let identity = to.identity("button", name, &spot.id, true);
            let mut known = to.known.borrow_mut();
            let runs = &mut known.runs;
            let state = runs.press_state(&identity, &spot.id, Some(&line.key), Some(name));
            let mut says = says.clone();
            extend(&mut says, state);
            extend(&mut says, defined([("id", Some(json!(name)))]));
            says
        });
        let actions: Vec<_> = actions.collect();
        let actions = (!actions.is_empty()).then(|| actions.into());
        let is_selected = options.selected.as_ref();
        let key = Some(json!(&*line.key));
        match &line.of {
            LineOf::Row((_, row)) => defined([
                ("key", key),
                ("cells", Some(cells_of(*row, &line.key, spot, options))),
                (
                    "picture",
                    options
                        .picture
                        .as_ref()
                        .and_then(|of| of(row))
                        .map(Value::from),
                ),
                ("selected", is_selected.and_then(|is| is(row).tell())),
                ("level", options.level.as_ref().map(|of| of(row).into())),
                (
                    "collapsed",
                    options
                        .collapsed
                        .as_ref()
                        .and_then(|is| is(row))
                        .map(Value::from),
                ),
                (
                    "opens",
                    flag(
                        options.on_open.is_some()
                            && options.opens.as_ref().is_none_or(|is| is(row)),
                    ),
                ),
                ("actions", actions),
            ])
            .into(),
            LineOf::Group { at, rows, .. } => {
                let group = self.groups.get(*at);
                let rows = self.all.get(rows.clone()).unwrap_or_default();
                let selected = is_selected.and_then(|is| {
                    let rows = rows.iter().map(|(_, row)| is(row));
                    Selected::of_group(rows).tell()
                });
                let heading = defined([
                    ("text", group.map(|group| json!(group.title))),
                    (
                        "info",
                        group.and_then(|group| Some(json!(group.info.as_ref()?))),
                    ),
                ]);
                defined([
                    ("key", key),
                    ("cells", Some(json!([heading]))),
                    ("heading", flag(true)),
                    ("selected", selected),
                    (
                        "collapsed",
                        group.and_then(|group| group.collapsed).map(Value::from),
                    ),
                    ("actions", actions),
                ])
                .into()
            }
        }
    }
}

fn cells_of<'r, S: 'static, Item>(
    row: &'r Item,
    key: &str,
    spot: &Spot<S>,
    options: &Options<'r, S, Item>,
) -> Value {
    let cells = options.columns.iter().map(|column| {
        let cell = (column.cell)(row);
        let is_fixed = column
            .editing
            .as_ref()
            .is_some_and(|editing| !editing.can(row));
        let refused = {
            let to = spot.to.borrow();
            let identity = to.identity("field", &column.name, &spot.id, true);
            let mut known = to.known.borrow_mut();
            let runs = &mut known.runs;
            runs.refusal(
                &identity,
                cell.text(),
                &spot.id,
                Some(key),
                Some(&column.name),
            )
        };
        cell.tell(refused, is_fixed)
    });
    cells.collect()
}
