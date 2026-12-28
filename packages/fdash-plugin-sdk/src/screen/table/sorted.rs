//! Sorts the rows of one table, for every drawing. As long as the values are the same the order stays, and a row with a new value is
//! put at its place among the others.
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use super::compare::SortKey;

/// Up to so many changed rows are put at their new places; with more, all are sorted again.
const MOST_MOVED: usize = 200;

/// What the rows of a list are sorted by.
pub(crate) struct By {
    pub keys: Vec<SortKey>,
    /// In a tree a row is sorted among those with the same parent, and takes what lies below it along.
    pub levels: Option<Vec<usize>>,
    pub is_descending: bool,
}

struct Sorted {
    by: By,
    order: Vec<usize>,
}

/// The lists of a table: that of each group, or one without groups.
#[derive(Default)]
pub(crate) struct SortedRows(HashMap<String, Sorted>);

impl SortedRows {
    /// The places of the rows in the author's list, in the order they show.
    pub fn sort(&mut self, part: &str, by: By) -> Vec<usize> {
        let known = self.0.get(part);
        let order = known.and_then(|known| after(known, &by));
        let order = order.unwrap_or_else(|| by.order());
        let sorted = Sorted {
            by,
            order: order.clone(),
        };
        self.0.insert(part.to_owned(), sorted);
        order
    }

    /// Forgets the lists that are not there any more.
    pub fn keep_only(&mut self, parts: &HashSet<String>) {
        self.0.retain(|part, _| parts.contains(part));
    }
}

/// The order from the one before; nothing when sorting anew is as good.
fn after(Sorted { by: old, order }: &Sorted, by: &By) -> Option<Vec<usize>> {
    let is_alike = old.is_descending == by.is_descending
        && old.levels == by.levels
        && old.keys.len() == by.keys.len();
    if !is_alike {
        return None;
    }
    let pairs = old.keys.iter().zip(&by.keys).enumerate();
    let moved = pairs.filter(|(_, (old, new))| old != new);
    let mut moved: Vec<usize> = moved.map(|(at, _)| at).collect();
    if moved.is_empty() {
        return Some(order.clone());
    }
    if by.levels.is_some() || moved.len() > MOST_MOVED {
        return None;
    }
    let gone: HashSet<_> = moved.iter().copied().collect();
    let others = order.iter().copied();
    let others: Vec<_> = others.filter(|at| !gone.contains(at)).collect();
    moved.sort_by(|one, other| by.compare(*one, *other));
    let mut order = Vec::with_capacity(by.keys.len());
    let mut rest = others.as_slice();
    for one in moved {
        let before = rest.partition_point(|other| by.compare(*other, one) == Ordering::Less);
        let (first, last) = rest.split_at(before);
        order.extend(first);
        order.push(one);
        rest = last;
    }
    order.extend(rest);
    Some(order)
}

impl By {
    /// Equal values keep the order of the author.
    fn compare(&self, one: usize, other: usize) -> Ordering {
        let order = self.keys.get(one).cmp(&self.keys.get(other));
        let order = if self.is_descending {
            order.reverse()
        } else {
            order
        };
        order.then(one.cmp(&other))
    }

    fn order(&self) -> Vec<usize> {
        let mut all: Vec<usize> = (0..self.keys.len()).collect();
        match &self.levels {
            None => all.sort_by(|one, other| self.compare(*one, *other)),
            Some(levels) => all = self.among(&all, levels),
        }
        all
    }

    /// Splits rows where one begins that is not below the one before, and sorts these parts, each inside first.
    fn among(&self, rows: &[usize], levels: &[usize]) -> Vec<usize> {
        let mut branches: Vec<(usize, Vec<usize>)> = vec![];
        let mut top = 0;
        for at in rows {
            let depth = levels.get(*at).copied().unwrap_or_default();
            match branches.last_mut() {
                Some((_, below)) if depth > top => below.push(*at),
                _ => {
                    branches.push((*at, vec![]));
                    top = depth;
                }
            }
        }
        branches.sort_by(|(one, _), (other, _)| self.compare(*one, *other));
        let sorted = branches.into_iter().flat_map(|(first, below)| {
            let below = self.among(&below, levels);
            [first].into_iter().chain(below)
        });
        sorted.collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn by(values: &[&str], levels: Option<&[usize]>, is_descending: bool) -> By {
        By {
            keys: values.iter().map(|value| SortKey::from(*value)).collect(),
            levels: levels.map(<[usize]>::to_vec),
            is_descending,
        }
    }

    #[test]
    fn equal_values_keep_the_order_of_the_author() {
        let mut rows = SortedRows::default();
        assert_eq!(rows.sort("", by(&["b", "a", "B"], None, false)), [1, 0, 2]);
        assert_eq!(rows.sort("", by(&["b", "a", "B"], None, true)), [0, 2, 1]);
    }

    #[test]
    fn changed_rows_go_to_the_places_a_new_sorting_gives_them() {
        let mut rows = SortedRows::default();
        let mut values: Vec<String> = (0..50).map(|at| format!("{}", at * 7 % 50)).collect();
        for step in 0..40 {
            values[step] = format!("{}", (step * 31) % 50);
            values[49 - step] = "7".to_owned();
            let texts: Vec<&str> = values.iter().map(String::as_str).collect();
            let anew = SortedRows::default().sort("", by(&texts, None, step % 2 == 0));
            assert_eq!(rows.sort("", by(&texts, None, step % 2 == 0)), anew);
        }
    }

    #[test]
    fn a_row_takes_along_what_lies_below_it() {
        let mut rows = SortedRows::default();
        let tree = by(&["b", "z", "y", "a", "x"], Some(&[0, 1, 1, 0, 1]), false);
        assert_eq!(rows.sort("", tree), [3, 4, 0, 2, 1]);
    }
}
