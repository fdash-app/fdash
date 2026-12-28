//! What stands below each other in a table: groups in their order, the rows of each sorted among themselves, folded ones left out.
use std::ops::Range;

use super::options::Options;
use super::rows::{AnyGroup, AnyRows, Row};
use super::sorted::{By, SortedRows};
use crate::screen::drawing::Sort;

/// Begins the key of a line that is the heading of a group.
pub(crate) const GROUP: &str = "group:";

#[derive(Clone, Copy)]
pub(crate) enum Line {
    /// With its place among all rows.
    Row(usize),
    /// The heading of a group, with its place among the groups.
    Group(usize),
}

/// What stands above the rows of a group.
pub(crate) struct Heading {
    /// Of the line.
    pub key: String,
    pub title: String,
    pub info: Option<String>,
    pub collapsed: Option<bool>,
    /// The places of its rows among all.
    pub rows: Range<usize>,
}

/// The lines of a table without its rows, as those are the author's to change.
#[derive(Default)]
pub(crate) struct Lines {
    pub lines: Vec<Line>,
    /// Of all rows in the order of the author, also those of folded groups.
    pub keys: Vec<Box<str>>,
    pub groups: Vec<Heading>,
}

pub(crate) struct Sorting<'s, 'r> {
    pub options: &'s Options<'r>,
    pub sort: Option<&'s Sort>,
    pub sorter: &'s mut SortedRows,
}

impl<'r> Sorting<'_, 'r> {
    /// The places of the rows in the order they show.
    fn order(&mut self, part: &str, rows: &[Row<'r>]) -> Option<&[usize]> {
        let sort = self.sort?;
        let mut columns = self.options.columns.iter();
        let column = columns.find(|column| column.name == sort.column)?;
        let value = column.sort.as_ref()?;
        let level = self.options.level.as_ref();
        let by = By {
            count: rows.len(),
            key: &|at| rows.get(at).map(|row| value(*row)).unwrap_or_default(),
            levels: level.map(|level| rows.iter().map(|row| level(*row)).collect()),
            is_descending: sort.descending,
        };
        Some(self.sorter.sort(part, by))
    }
}

impl Lines {
    /// Answers all rows too, in the order of the author.
    pub fn new<'r>(
        rows: AnyRows<'r>,
        key: &dyn Fn(Row) -> String,
        mut sorting: Sorting<'_, 'r>,
    ) -> (Self, Vec<Row<'r>>) {
        sorting.sorter.begin();
        let mut found = Self::default();
        let groups = match rows {
            AnyRows::List(rows) => {
                found.add("", &rows, false, key, &mut sorting);
                return (found, rows);
            }
            AnyRows::Groups(groups) => groups,
        };
        let mut all = vec![];
        for group in groups {
            let AnyGroup {
                key: name,
                title,
                info,
                rows,
                collapsed,
            } = group;
            let heading = Heading {
                key: format!("{GROUP}{name}"),
                title,
                info,
                collapsed,
                rows: all.len()..all.len() + rows.len(),
            };
            found.lines.push(Line::Group(found.groups.len()));
            found.add(&heading.key, &rows, heading.is_folded(), key, &mut sorting);
            found.groups.push(heading);
            all.extend(rows);
        }
        (found, all)
    }

    fn add<'r>(
        &mut self,
        part: &str,
        rows: &[Row<'r>],
        is_folded: bool,
        key: &dyn Fn(Row) -> String,
        sorting: &mut Sorting<'_, 'r>,
    ) {
        let first = self.keys.len();
        self.keys
            .extend(rows.iter().map(|row| key(*row).into_boxed_str()));
        if is_folded {
            return;
        }
        match sorting.order(part, rows) {
            Some(order) => {
                let order = order.iter().map(|at| Line::Row(first + at));
                self.lines.extend(order);
            }
            None => self.lines.extend((first..self.keys.len()).map(Line::Row)),
        }
    }

    pub fn key(&self, line: Line) -> &str {
        match line {
            Line::Row(at) => self.keys.get(at).map_or("", |key| key),
            Line::Group(at) => self.groups.get(at).map_or("", |group| &group.key),
        }
    }

    /// Where the line with this key stands.
    pub fn place(&self, key: &str) -> Option<usize> {
        self.lines.iter().position(|line| self.key(*line) == key)
    }

    pub fn find(&self, key: &str) -> Option<Line> {
        self.lines.get(self.place(key)?).copied()
    }
}

impl Heading {
    pub fn is_folded(&self) -> bool {
        self.collapsed == Some(true)
    }
}
