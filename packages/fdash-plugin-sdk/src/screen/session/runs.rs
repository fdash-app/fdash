//! Which buttons are busy and what failed where.
use serde_json::{Map, Value};

use crate::screen::error::Error;

/// Where a handler belongs: a button, a field, or something in a row. What fails stands there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    pub id: String,
    pub row: Option<String>,
    /// The button of the row, or the column.
    pub in_row: Option<String>,
    /// A button is busy while its handler works.
    pub is_button: bool,
    /// Enter in a field, whose text another handler takes: neither does the work of the other.
    pub is_enter: bool,
}

/// A handler at a place that has not ended.
struct Begun {
    place: Place,
    number: u64,
    /// The user has done the same again since then, so only that counts, however it ends.
    is_outdated: bool,
}

#[derive(Default)]
struct Run {
    number: u64,
    is_busy: bool,
    error: Option<String>,
    /// What identifies the element at the place, as it was drawn first with this state: for another one the state is over.
    identity: Option<String>,
    /// The version of the update that told its error, once one has.
    told_in: Option<u64>,
    /// The value beside a refusal, as it was drawn first: with another one the refusal is over.
    value: Option<String>,
}

/// So many lost texts are told at once; older ones than that nobody puts right any more.
const MOST_LOST: usize = 10;

struct Failure {
    reason: String,
    /// The version of the update that told it, once one has.
    told_in: Option<u64>,
}

impl Failure {
    fn new(reason: String) -> Self {
        Self {
            reason,
            told_in: None,
        }
    }
}

#[derive(Default)]
pub(crate) struct Runs {
    /// Few at a time, so a list is enough.
    runs: Vec<(Place, Run)>,
    begun: Vec<Begun>,
    last: u64,
    /// The last one that began for the file before: it has no place in the one that a viewer shows now.
    last_before: u64,
    /// The newest drawing in which the user has done something.
    seen: u64,
    failure: Option<Failure>,
    lost: Vec<String>,
}

impl Runs {
    fn find(&mut self, id: &str, row: Option<&str>, in_row: Option<&str>) -> Option<&mut Run> {
        let is_it = |place: &Place| {
            place.id == id && place.row.as_deref() == row && place.in_row.as_deref() == in_row
        };
        let found = self.runs.iter_mut().find(|(place, _)| is_it(place));
        found.map(|(_, run)| run)
    }

    fn remove(&mut self, id: &str, row: Option<&str>, in_row: Option<&str>) {
        self.runs.retain(|(place, _)| {
            place.id != id || place.row.as_deref() != row || place.in_row.as_deref() != in_row
        });
    }

    /// What a button says of its handler. One at work is busy whatever it says meanwhile.
    pub fn press_state(
        &mut self,
        identity: &str,
        id: &str,
        row: Option<&str>,
        action: Option<&str>,
    ) -> Map<String, Value> {
        let mut says = Map::new();
        let Some(run) = self.find(id, row, action) else {
            return says;
        };
        if run.is_busy {
            says.insert("busy".to_owned(), true.into());
        } else if run.identity.get_or_insert_with(|| identity.to_owned()) == identity
            && let Some(error) = &run.error
        {
            says.insert("error".to_owned(), error.as_str().into());
        }
        says
    }

    /// Why the last text typed into a field or a cell did not count.
    pub fn refusal(
        &mut self,
        identity: &str,
        value: &str,
        id: &str,
        row: Option<&str>,
        column: Option<&str>,
    ) -> Option<String> {
        let run = self.find(id, row, column)?;
        let error = run.error.clone()?;
        let is_same = run.identity.get_or_insert_with(|| identity.to_owned()) == identity;
        if is_same && run.value.get_or_insert_with(|| value.to_owned()) == value {
            return Some(error);
        }
        self.remove(id, row, column);
        None
    }

    /// Of a handler without a place, or whose place is gone: until the user, who has seen it, does something else or puts it away. That a text was
    /// lost stays until it is put away: the next step of the user came perhaps before they could see it.
    pub fn failure(&self) -> Option<String> {
        let failure = self.failure.iter().map(|failure| &failure.reason);
        let all: Vec<_> = self.lost.iter().chain(failure).cloned().collect();
        (!all.is_empty()).then(|| all.join("\n"))
    }

    pub fn forget_failure(&mut self) {
        self.failure = None;
        self.lost.clear();
    }

    /// The user interface has the drawing with this version.
    pub fn told(&mut self, version: u64) {
        if let Some(failure) = &mut self.failure {
            failure.told_in.get_or_insert(version);
        }
        for (_, run) in &mut self.runs {
            if run.error.is_some() && run.identity.is_some() {
                run.told_in.get_or_insert(version);
            }
        }
    }

    /// The user did something in the drawing with this version.
    pub fn saw(&mut self, version: u64) {
        self.seen = self.seen.max(version);
    }

    /// The user did something else in the drawing `seen`: a failure that did not stand there yet has still to be read.
    pub fn go_on(&mut self, seen: u64) {
        let is_read = |failure: &mut Failure| failure.told_in.is_some_and(|told| told <= seen);
        self.failure.take_if(is_read);
    }

    /// Forgets what belongs to elements that are gone, or others by now.
    pub fn keep_only(&mut self, identity_of: impl Fn(&str) -> Option<String>) {
        self.runs.retain(|(place, run)| {
            let Some(now) = identity_of(&place.id) else {
                return false;
            };
            let is_known = match &run.identity {
                _ if run.is_busy => now.starts_with("button"),
                identity => identity.as_ref().is_none_or(|identity| *identity == now),
            };
            place.row.is_some() || is_known
        });
    }

    /// A viewer went to another file: what was refused or failed in the one before does not stand in this one. A reason that the user
    /// has not seen yet stands above, as does one that comes only now. A button at work stays busy.
    pub fn stepped(&mut self) {
        self.last_before = self.last;
        let (failure, seen) = (&mut self.failure, self.seen);
        self.runs.retain(|(place, run)| {
            if run.told_in.is_none_or(|told| told > seen)
                && let Some(error) = &run.error
            {
                *failure = Some(Failure::new(error.clone()));
            }
            place.is_button && run.error.is_none()
        });
    }

    pub fn is_busy(&mut self, place: &Place) -> bool {
        self.of(place).is_some_and(|run| run.is_busy)
    }

    fn of(&mut self, place: &Place) -> Option<&mut Run> {
        self.find(&place.id, place.row.as_deref(), place.in_row.as_deref())
    }

    /// Says at a place that what the user did there did not count; above everything when there is no such place.
    /// `seen`: the drawing in which they did it.
    pub fn refuse(&mut self, place: Option<Place>, seen: u64, typed: &str) {
        self.go_on(seen);
        let error = Error::screen_changed(typed);
        match place {
            None => self.changed(&error),
            Some(place) => {
                let run = Run {
                    error: Some(error.reason()),
                    ..Run::default()
                };
                self.put(place, run);
            }
        }
    }

    fn put(&mut self, place: Place, run: Run) {
        self.remove(&place.id, place.row.as_deref(), place.in_row.as_deref());
        self.runs.push((place, run));
    }

    fn changed(&mut self, error: &Error) {
        if !error.is_loss {
            self.failure = Some(Failure::new(error.reason()));
            return;
        }
        self.lost.push(error.reason());
        let old = self.lost.len().saturating_sub(MOST_LOST);
        self.lost.drain(..old);
    }

    /// A handler begins at a place: what stood there is over. Answers its number.
    pub fn begin(&mut self, place: Option<&Place>) -> u64 {
        self.last += 1;
        if let Some(place) = place {
            let run = Run {
                number: self.last,
                ..Run::default()
            };
            self.put(place.clone(), run);
            // One from before a step was for another file, so the same done in this one says nothing of it.
            let before = self.last_before;
            for older in &mut self.begun {
                older.is_outdated |= older.place == *place && older.number > before;
            }
            self.begun.push(Begun {
                place: place.clone(),
                number: self.last,
                is_outdated: false,
            });
        }
        self.last
    }

    /// Of the handler that began last.
    pub fn last_number(&self) -> u64 {
        self.last
    }

    /// The handler goes on after it answered.
    pub fn works(&mut self, place: &Place) {
        if place.is_button
            && let Some(run) = self.of(place)
        {
            run.is_busy = true;
        }
    }

    /// The handler with this number is done.
    pub fn end(&mut self, place: Option<&Place>, number: u64, failed: Option<&Error>) {
        let at = self.begun.iter().position(|one| one.number == number);
        let is_outdated = at.is_some_and(|at| self.begun.swap_remove(at).is_outdated);
        let failed = failed.filter(|error| error.is_change || !is_outdated);
        let mut place = place;
        if number <= self.last_before {
            // It has no place in the next file, and what the user did there since then was for that one.
            let own = place.filter(|place| self.of(place).is_some_and(|run| run.number == number));
            if let Some(own) = own {
                self.remove(&own.id, own.row.as_deref(), own.in_row.as_deref());
            }
            place = None;
        }
        let known = place.and_then(|place| self.of(place));
        let is_known = known.is_some();
        let own = known.filter(|run| run.number == number);
        match failed {
            Some(error) if !error.is_change => match own {
                Some(run) => {
                    run.is_busy = false;
                    run.error = Some(error.reason());
                }
                None if !is_known => self.failure = Some(Failure::new(error.reason())),
                // Something newer stands there.
                None => {}
            },
            _ => {
                if own.is_some()
                    && let Some(place) = place
                {
                    self.remove(&place.id, place.row.as_deref(), place.in_row.as_deref());
                }
                if let Some(error) = failed {
                    self.changed(error);
                }
            }
        }
    }
}
