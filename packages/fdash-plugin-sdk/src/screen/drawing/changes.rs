//! What to tell of a drawing to who has the one before.
use std::rc::Rc;

use serde_json::{Map, Value};

use super::{Drawing, InView};
use crate::screen::wire::object;

impl Drawing {
    /// All of it without one before.
    pub fn changes_since(&self, before: Option<&Self>) -> Map<String, Value> {
        let known = |id: &str| before?.parts.get(id);
        let mut elements: Vec<Value> = vec![];
        let mut rows: Vec<Value> = vec![];
        for (id, element) in self.elements() {
            let before = known(id);
            if before.and_then(|before| before.element.as_ref()) != Some(element) {
                elements.push(Value::clone(element));
            }
            if let Some(in_view) = self.rows_of(id) {
                let before = before.and_then(|before| before.in_view.as_ref());
                runs_of(id, in_view, before, &mut rows);
            }
        }
        let old = before.into_iter().flat_map(Self::elements);
        let gone = old.filter(|(id, _)| !self.has(id));
        let removed: Vec<Value> = gone.map(|(id, _)| id.into()).collect();
        let all = [("elements", elements), ("removed", removed), ("rows", rows)];
        let some = all.into_iter().filter(|(_, list)| !list.is_empty());
        object(some.map(|(name, list)| (name, list.into())).collect())
    }
}

/// The rows that are others than before, those beside each other together.
fn runs_of(
    table: &str,
    InView { from, rows }: &InView,
    before: Option<&InView>,
    to: &mut Vec<Value>,
) {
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
    for (from, rows) in runs {
        let says = vec![
            ("table", table.into()),
            ("from", from.into()),
            ("rows", rows.into()),
        ];
        to.push(object(says).into());
    }
}
