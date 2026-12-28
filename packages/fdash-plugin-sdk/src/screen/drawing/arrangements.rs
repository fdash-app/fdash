//! The parts inside a `by_room`, so that a part that stands in both arrangements is one element: with its value, what is typed into it
//! and its focus.
use std::collections::HashMap;
use std::panic::Location;

use super::Drawing;

/// The line of code that wrote a part.
pub(crate) type At = &'static Location<'static>;

/// One of the two arrangements of a `by_room`, by its id.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Side {
    pub by_room: String,
    pub is_wide: bool,
}

/// It is the same part when it has the same key, wherever it stands in them, or when the same line of code wrote it, the same time
/// in both.
#[derive(PartialEq, Eq, Hash)]
enum Part {
    Key(String),
    Line(At, usize),
}

struct Place {
    id: String,
    sides: Vec<Side>,
}

pub(crate) struct Arrangements {
    outermost: String,
    pub sides: Vec<Side>,
    places: HashMap<Part, Vec<Place>>,
    /// How often a line has written something, in each arrangement.
    counts: HashMap<(Vec<Side>, At), usize>,
}

/// Two places that are never drawn together: they stand in different arrangements of the same `by_room`.
fn are_apart(one: &[Side], other: &[Side]) -> bool {
    one.iter().any(|side| {
        let mut others = other.iter();
        others.any(|its| its.by_room == side.by_room && its.is_wide != side.is_wide)
    })
}

impl Arrangements {
    pub fn new(outermost: String) -> Self {
        Self {
            outermost,
            sides: vec![],
            places: HashMap::new(),
            counts: HashMap::new(),
        }
    }

    /// The id of a part whose place would give it `own`, and whether it was written before for another arrangement.
    pub fn place(
        &mut self,
        at: At,
        key: Option<&str>,
        own: String,
    ) -> Result<(String, bool), String> {
        let sides = self.sides.clone();
        let part = match key {
            Some(key) => Part::Key(key.to_owned()),
            None => {
                let count = self.counts.entry((sides.clone(), at)).or_default();
                *count += 1;
                Part::Line(at, *count)
            }
        };
        let known = self.places.entry(part).or_default();
        let is_apart = known.iter().all(|place| are_apart(&place.sides, &sides));
        if let Some(key) = key
            && !is_apart
        {
            return Err(format!(
                "Two parts of one arrangement in ui.by_room have the key '{key}'"
            ));
        }
        let first = known.first().filter(|_| is_apart);
        let is_again = first.is_some();
        let id = match (first, key) {
            (Some(first), _) => first.id.clone(),
            (None, Some(key)) => format!("{}.:{key}", self.outermost),
            (None, None) => own,
        };
        let place = Place {
            id: id.clone(),
            sides,
        };
        known.push(place);
        Ok((id, is_again))
    }
}

impl<S> Drawing<S> {
    pub fn begin_arrangements(&mut self, outermost: &str) {
        self.arrangements = Some(Arrangements::new(outermost.to_owned()));
    }

    pub fn enter(&mut self, side: Side) {
        if let Some(arrangements) = &mut self.arrangements {
            arrangements.sides.push(side);
        }
    }

    pub fn leave(&mut self) {
        if let Some(arrangements) = &mut self.arrangements {
            arrangements.sides.pop();
        }
    }
}
