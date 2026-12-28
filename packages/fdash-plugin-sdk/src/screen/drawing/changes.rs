//! What to tell of a drawing to who has the one before.
use std::rc::Rc;

use serde_json::{Map, Value, json};

use super::{Drawing, InView};

impl<S> Drawing<S> {
    /// All of it without one before.
    pub fn changes_since(&self, before: Option<&Self>) -> Map<String, Value> {
        let is_same = |id: &String| {
            before.is_some_and(|before| before.elements.get(id) == self.elements.get(id))
        };
        let changed = self.order.iter().filter(|id| !is_same(id));
        let elements = changed.filter_map(|id| self.elements.get(id).map(|one| Value::clone(one)));
        let old = before.into_iter().flat_map(|before| &before.order);
        let removed = old.filter(|id| !self.elements.contains_key(*id));
        let rows = self.tables.iter().flat_map(|(table, in_view)| {
            let before = before.and_then(|before| before.tables.get(table));
            runs_of(table, in_view, before)
        });
        let all: [(_, Vec<Value>); 3] = [
            ("elements", elements.collect()),
            ("removed", removed.map(|id| json!(id)).collect()),
            ("rows", rows.collect()),
        ];
        let some = all.into_iter().filter(|(_, list)| !list.is_empty());
        some.map(|(name, list)| (name.to_owned(), list.into()))
            .collect()
    }
}

/// The rows that are others than before, those beside each other together.
fn runs_of(table: &str, InView { from, rows }: &InView, before: Option<&InView>) -> Vec<Value> {
    let is_same = |place: usize, row: &Rc<Value>| {
        before.is_some_and(|before| {
            let at = place.checked_sub(before.from);
            at.and_then(|at| before.rows.get(at)) == Some(row)
        })
    };
    let mut runs: Vec<(usize, Vec<Value>)> = vec![];
    for (place, row) in (*from..).zip(rows) {
        if is_same(place, row) {
            continue;
        }
        match runs.last_mut() {
            Some((first, run)) if *first + run.len() == place => run.push(Value::clone(row)),
            _ => runs.push((place, vec![Value::clone(row)])),
        }
    }
    let told = |(from, rows)| json!({ "table": table, "from": from, "rows": rows });
    runs.into_iter().map(told).collect()
}
