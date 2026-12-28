//! The parts inside a `by_room`, so that a part that stands in both arrangements is one element: with its value, what is typed into it
//! and its focus.
use std::panic::Location;

use super::Drawing;
use crate::screen::by_name::ByName;

/// The line of code that wrote a part.
pub(crate) type At = &'static Location<'static>;

/// One of the two arrangements of a `by_room`, by its id.
#[derive(Debug, Clone)]
pub(crate) struct Side {
    pub by_room: String,
    pub is_wide: bool,
}

struct Place {
    id: String,
    sides: Vec<Side>,
}

pub(crate) struct Arrangements {
    outermost: String,
    pub sides: Vec<Side>,
    /// By the key, or by the line and how often it has written something.
    places: ByName<Vec<Place>>,
    /// How often a line has written something, in each arrangement.
    counts: ByName<usize>,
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
            places: ByName::default(),
            counts: ByName::default(),
        }
    }

    /// It is the same part when it has the same key, wherever it stands in them, or when the same line of code wrote it, the same time in
    /// both. The id of a part whose place would give it `own`, and whether it was written before for another arrangement.
    pub fn place(
        &mut self,
        line: &str,
        key: Option<&str>,
        own: String,
    ) -> Result<(String, bool), String> {
        let sides = self.sides.clone();
        let part = match key {
            Some(key) => format!(":{key}"),
            None => {
                let mut inside = line.to_owned();
                for side in &sides {
                    inside.push_str(if side.is_wide { " wide " } else { " narrow " });
                    inside.push_str(&side.by_room);
                }
                let count = self.counts.of(&inside);
                *count += 1;
                format!("{line}#{count}")
            }
        };
        let known = self.places.of(&part);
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

impl Drawing {
    /// Answers whether it is the outermost one, which ends them.
    pub fn begin_arrangements(&mut self, id: &str) -> bool {
        let is_outermost = self.arrangements.is_none();
        if is_outermost {
            self.arrangements = Some(Arrangements::new(id.to_owned()));
        }
        is_outermost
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
