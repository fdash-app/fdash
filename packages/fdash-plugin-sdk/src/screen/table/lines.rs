//! What stands below each other in a table: groups in their order, the rows of each sorted among themselves, folded ones left out.
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

use super::options::Options;
use super::rows::{Group, Rows};
use super::sorted::{By, SortedRows};
use crate::screen::drawing::Sort;

pub(crate) struct Line<Row> {
    pub key: Rc<str>,
    pub of: LineOf<Row>,
}

pub(crate) enum LineOf<Row> {
    Row(Row),
    /// The heading of a group, with the places of its rows among all.
    Group {
        rows: Range<usize>,
        is_folded: bool,
        /// Which of the groups it is.
        at: usize,
    },
}

pub(crate) struct Lines<'r, Item> {
    /// A row with its place among all.
    pub lines: Vec<Line<(usize, &'r Item)>>,
    /// All rows in the order of the author, also those of folded groups.
    pub all: Vec<(Rc<str>, &'r Item)>,
    pub groups: Vec<Group<'r, Item>>,
}

pub(crate) struct Sorting<'s, 'r, S, Item> {
    pub options: &'s Options<'r, S, Item>,
    pub sort: Option<&'s Sort>,
    pub sorter: &'s mut SortedRows,
}

impl<'r, S, Item> Sorting<'_, 'r, S, Item> {
    /// The places of the rows in the order they show.
    fn order(&mut self, part: &str, rows: &[&'r Item]) -> Option<Vec<usize>> {
        let sort = self.sort?;
        let mut columns = self.options.columns.iter();
        let column = columns.find(|column| column.name == sort.column)?;
        let value = column.sort.as_ref()?;
        let level = self.options.level.as_ref();
        let by = By {
            keys: rows.iter().map(|row| value(row)).collect(),
            levels: level.map(|level| rows.iter().map(|row| level(row)).collect()),
            is_descending: sort.descending,
        };
        Some(self.sorter.sort(part, by))
    }
}

impl<'r, Item> Lines<'r, Item> {
    pub fn new<S>(
        rows: Rows<'r, Item>,
        key: impl Fn(&Item) -> Rc<str>,
        mut sorting: Sorting<'_, 'r, S, Item>,
    ) -> Self {
        let mut found = Self {
            lines: vec![],
            all: vec![],
            groups: vec![],
        };
        match rows {
            Rows::List(rows) => found.add("", &rows, false, &key, &mut sorting),
            Rows::Groups(groups) => {
                for (at, group) in groups.into_iter().map(|kept| kept.0).enumerate() {
                    let heading: Rc<str> = format!("group:{}", group.key).into();
                    let is_folded = group.collapsed == Some(true);
                    let first = found.all.len();
                    let rows = first..first + group.rows.len();
                    let of = LineOf::Group {
                        rows,
                        is_folded,
                        at,
                    };
                    let key_of_heading = Rc::clone(&heading);
                    found.lines.push(Line {
                        key: key_of_heading,
                        of,
                    });
                    found.add(&heading, &group.rows, is_folded, &key, &mut sorting);
                    found.groups.push(group);
                }
                let parts = found.groups.iter();
                let parts: HashSet<_> = parts.map(|one| format!("group:{}", one.key)).collect();
                sorting.sorter.keep_only(&parts);
            }
        }
        found
    }

    fn add<S>(
        &mut self,
        part: &str,
        rows: &[&'r Item],
        is_folded: bool,
        key: &impl Fn(&Item) -> Rc<str>,
        sorting: &mut Sorting<'_, 'r, S, Item>,
    ) {
        let first = self.all.len();
        self.all.extend(rows.iter().map(|row| (key(row), *row)));
        if is_folded {
            return;
        }
        let order = sorting.order(part, rows);
        let order = order.unwrap_or_else(|| (0..rows.len()).collect());
        for at in order {
            if let Some((key, row)) = self.all.get(first + at) {
                let of = LineOf::Row((first + at, *row));
                let key = Rc::clone(key);
                self.lines.push(Line { key, of });
            }
        }
    }
}
