//! Why a description cannot be drawn, though each of its elements is right by itself: whoever walks from an element to
//! those inside it has to come to an end, and to each of them once.

use std::collections::HashSet;

use fdash_contracts::SCREEN_ROOT;

use super::description::Elements;
use super::element::{Id, children_of};
use crate::limits;

pub fn structure_problem(elements: &Elements) -> Option<String> {
    let size = elements.by_id.len();
    if size > limits::ELEMENTS {
        let most = limits::ELEMENTS;
        return Some(format!("It has {size} elements, and {most} are the most"));
    }
    let root = Id::from(SCREEN_ROOT);
    let mut in_order = vec![&root];
    let mut placed = HashSet::from([&root]);
    for id in elements.iter().flat_map(children_of) {
        if !placed.insert(id) {
            let id = id.to_string_lossy();
            return Some(format!("The element '{id}' stands in more than one place"));
        }
        in_order.push(id);
    }
    // Each has one place, and those it begins with have none, so this ends.
    let mut reached = HashSet::new();
    let mut level = vec![&root];
    level.extend(elements.by_id.keys().filter(|id| !placed.contains(id)));
    let mut depth = 0;
    while !level.is_empty() {
        if depth > limits::DEPTH {
            let most = limits::DEPTH;
            return Some(format!("Its elements lie more than {most} levels deep"));
        }
        reached.extend(level.iter().copied());
        let inside = level.iter().filter_map(|id| elements.get(id));
        level = inside.flat_map(children_of).collect();
        depth += 1;
    }
    // Those that stand in each other form a ring, which nothing leads to.
    let lost = in_order.into_iter().find(|id| !reached.contains(id))?;
    let id = lost.to_string_lossy();
    Some(format!("The element '{id}' stands inside itself"))
}
