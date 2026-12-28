//! Sorts the rows of one table, for every drawing. As long as the values are the same the order stays, and a row with a new value is
//! put at its place among the others.
use std::cmp::Ordering;

use super::compare::SortKey;

/// Up to so many changed rows are put at their new places; with more, all are sorted again.
const MOST_MOVED: usize = 200;

/// What the rows of a list are sorted by.
pub(crate) struct By<'v> {
    pub count: usize,
    pub key: &'v dyn Fn(usize) -> SortKey,
    /// In a tree a row is sorted among those with the same parent, and takes what lies below it along.
    pub levels: Option<Vec<usize>>,
    pub is_descending: bool,
}

#[derive(Default)]
struct Sorted {
    keys: Vec<SortKey>,
    levels: Option<Vec<usize>>,
    is_descending: bool,
    order: Vec<usize>,
}

/// The lists of a table: that of each group, or one without groups.
#[derive(Default)]
pub(crate) struct SortedRows {
    /// The last one first, so that the next one mostly stands at the end.
    before: Vec<(String, Sorted)>,
    now: Vec<(String, Sorted)>,
}

impl SortedRows {
    /// A drawing begins: lists that it does not sort are forgotten with the next one.
    pub fn begin(&mut self) {
        self.before = std::mem::take(&mut self.now);
        self.before.reverse();
    }

    /// The places of the rows in the author's list, in the order they show.
    pub fn sort(&mut self, part: &str, by: By) -> &[usize] {
        let known = self.before.iter().rposition(|(known, _)| known == part);
        let known = known.map(|at| self.before.swap_remove(at).1);
        let mut sorted = known.unwrap_or_default();
        sorted.take(by);
        self.now.push((part.to_owned(), sorted));
        self.now.last().map_or(&[], |(_, sorted)| &sorted.order)
    }
}

/// The only place that sorts rows, as each kind of sorting is much code.
fn sort_by(places: &mut [usize], compare: &dyn Fn(usize, usize) -> Ordering) {
    places.sort_unstable_by(|one, other| compare(*one, *other));
}

impl Sorted {
    /// Goes over to new values; there is never a second set of them.
    fn take(&mut self, by: By) {
        let is_alike = self.is_descending == by.is_descending
            && self.levels == by.levels
            && self.keys.len() == by.count;
        self.is_descending = by.is_descending;
        self.levels = by.levels;
        self.keys.resize_with(by.count, SortKey::default);
        let mut moved = vec![];
        for (at, known) in self.keys.iter_mut().enumerate() {
            let key = (by.key)(at);
            if *known != key {
                *known = key;
                moved.push(at);
            }
        }
        if !is_alike || moved.len() > MOST_MOVED || (self.levels.is_some() && !moved.is_empty()) {
            self.order = self.anew();
        } else if !moved.is_empty() {
            self.put(moved);
        }
    }

    /// Puts a few rows at their new places.
    fn put(&mut self, mut moved: Vec<usize>) {
        // Their places are in the order of the author yet.
        let mut order = std::mem::take(&mut self.order);
        order.retain(|at| moved.binary_search(at).is_err());
        sort_by(&mut moved, &|one, other| self.compare(one, other));
        self.order.reserve(self.keys.len());
        let mut rest = order.as_slice();
        for one in moved {
            let before = rest.partition_point(|other| self.compare(*other, one) == Ordering::Less);
            let (first, last) = rest.split_at(before);
            self.order.extend(first);
            self.order.push(one);
            rest = last;
        }
        self.order.extend(rest);
    }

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

    fn anew(&self) -> Vec<usize> {
        let mut all: Vec<usize> = (0..self.keys.len()).collect();
        match &self.levels {
            None => sort_by(&mut all, &|one, other| self.compare(one, other)),
            Some(levels) => {
                let rows = std::mem::take(&mut all);
                self.among(&rows, levels, &mut all);
            }
        }
        all
    }

    /// Splits rows where one begins that is not below the one before, and sorts these parts, each inside first.
    fn among(&self, rows: &[usize], levels: &[usize], sorted: &mut Vec<usize>) {
        let depth = |at: &usize| levels.get(*at).copied().unwrap_or_default();
        let mut rest = rows;
        let mut branches = vec![];
        while let Some((first, after)) = rest.split_first() {
            let top = depth(first);
            let end = after.iter().position(|at| depth(at) <= top);
            let (below, others) = after.split_at(end.unwrap_or(after.len()));
            branches.push((*first, below));
            rest = others;
        }
        let mut places: Vec<usize> = (0..branches.len()).collect();
        let first = |at: usize| branches.get(at).map_or(0, |(first, _)| *first);
        sort_by(&mut places, &|one, other| {
            self.compare(first(one), first(other))
        });
        for (first, below) in places.into_iter().filter_map(|at| branches.get(at)) {
            sorted.push(*first);
            if !below.is_empty() {
                self.among(below, levels, sorted);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The order after another drawing with these values.
    fn sort(
        rows: &mut SortedRows,
        values: &[&str],
        levels: Option<&[usize]>,
        is_descending: bool,
    ) -> Vec<usize> {
        rows.begin();
        let by = By {
            count: values.len(),
            key: &|at| SortKey::from(values[at]),
            levels: levels.map(<[usize]>::to_vec),
            is_descending,
        };
        rows.sort("", by).to_vec()
    }

    #[test]
    fn equal_values_keep_the_order_of_the_author() {
        let mut rows = SortedRows::default();
        assert_eq!(sort(&mut rows, &["b", "a", "B"], None, false), [1, 0, 2]);
        assert_eq!(sort(&mut rows, &["b", "a", "B"], None, true), [0, 2, 1]);
        assert_eq!(sort(&mut rows, &["b", "a"], None, true), [0, 1]);
    }

    #[test]
    fn changed_rows_go_to_the_places_a_new_sorting_gives_them() {
        let mut rows = SortedRows::default();
        let mut values: Vec<String> = (0..50).map(|at| format!("{}", at * 7 % 50)).collect();
        for step in 0..40 {
            values[step] = format!("{}", (step * 31) % 50);
            values[49 - step] = "7".to_owned();
            let texts: Vec<&str> = values.iter().map(String::as_str).collect();
            // Every direction twice, so that the second time only the changed rows move.
            let is_descending = step % 4 < 2;
            let anew = sort(&mut SortedRows::default(), &texts, None, is_descending);
            assert_eq!(sort(&mut rows, &texts, None, is_descending), anew);
        }
    }

    #[test]
    fn a_row_takes_along_what_lies_below_it() {
        let mut rows = SortedRows::default();
        let sorted = sort(
            &mut rows,
            &["b", "z", "y", "a", "x"],
            Some(&[0, 1, 1, 0, 1]),
            false,
        );
        assert_eq!(sorted, [3, 4, 0, 2, 1]);
    }

    #[test]
    fn a_list_that_was_not_sorted_is_forgotten() {
        let mut rows = SortedRows::default();
        sort(&mut rows, &["b", "a"], None, false);
        rows.begin();
        rows.begin();
        assert!(rows.before.is_empty() && rows.now.is_empty());
    }
}
