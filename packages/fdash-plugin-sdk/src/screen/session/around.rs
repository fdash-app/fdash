//! What the screen of a viewer knows of the files around the shown one. fdash tells some on both sides, so that after a step the next
//! ones are known at once, before it has answered.
use serde_json::Value;

use crate::screen::file::FilePath;
use crate::screen::viewer::{Around, Neighbour};

pub(super) struct AroundFile {
    shown: FilePath,
    display_name: String,
    /// The nearest first, as those after it.
    before: Vec<Neighbour>,
    after: Vec<Neighbour>,
    first: Option<Neighbour>,
    last: Option<Neighbour>,
    /// 0 for the first.
    index: Option<usize>,
    count: Option<usize>,
}

fn neighbour(told: &Value) -> Option<Neighbour> {
    Some(Neighbour {
        path: FilePath::told(told.get("path")?)?,
        display_name: told.get("displayName")?.as_str()?.to_owned(),
    })
}

fn number(told: &Value, name: &str) -> Option<usize> {
    usize::try_from(told.get(name)?.as_u64()?).ok()
}

fn is_file(one: &Neighbour, other: &FilePath) -> bool {
    one.path.key() == other.key()
}

impl AroundFile {
    pub fn new(shown: &FilePath, display_name: &str) -> Self {
        Self {
            shown: shown.clone(),
            display_name: display_name.to_owned(),
            before: vec![],
            after: vec![],
            first: None,
            last: None,
            index: None,
            count: None,
        }
    }

    /// `message`: the message `around`, which says of which file it is.
    pub fn heard(&mut self, message: &Value) {
        let of = message.get("path").and_then(FilePath::told);
        // Another file: it was sent before fdash heard of the last step.
        if of.is_some_and(|of| of.key() == self.shown.key()) {
            self.told(message);
        }
    }

    /// `around`: `ScreenAround` of the contracts, about the shown file.
    pub fn told(&mut self, around: &Value) {
        let list = |name: &str| {
            let list = around.get(name).and_then(Value::as_array);
            list.into_iter().flatten().filter_map(neighbour).collect()
        };
        self.before = list("before");
        self.after = list("after");
        self.first = around.get("first").and_then(neighbour);
        self.last = around.get("last").and_then(neighbour);
        self.index = number(around, "index");
        self.count = number(around, "count");
    }

    /// The screen shows this one now.
    pub fn step(&mut self, to: &Neighbour) {
        if is_file(to, &self.shown) {
            return;
        }
        let place = |all: &[Neighbour]| all.iter().position(|one| is_file(one, &to.path));
        let (back, on) = (place(&self.before), place(&self.after));
        let shown = Neighbour {
            path: std::mem::replace(&mut self.shown, to.path.clone()),
            display_name: std::mem::replace(&mut self.display_name, to.display_name.clone()),
        };
        let at = self.index.unwrap_or_default();
        let index = if let Some(on) = on {
            pass(&mut self.after, &mut self.before, shown, on);
            Some(at + on + 1)
        } else if let Some(back) = back {
            pass(&mut self.before, &mut self.after, shown, back);
            at.checked_sub(back + 1)
        } else {
            self.before.clear();
            self.after.clear();
            let is =
                |one: &Option<Neighbour>| one.as_ref().is_some_and(|one| is_file(one, &to.path));
            match is(&self.first) {
                true => Some(0),
                false if is(&self.last) => self.count.and_then(|count| count.checked_sub(1)),
                false => None,
            }
        };
        self.index = self.index.and(index);
    }

    pub fn now(&self) -> Around {
        Around {
            previous: self.before.first().cloned(),
            next: self.after.first().cloned(),
            first: self.first.clone(),
            last: self.last.clone(),
            position: self.index.map(|index| index + 1),
            count: self.count,
        }
    }
}

/// Goes to the one at `place` of `ahead`: those passed are behind it then, the nearest first.
fn pass(ahead: &mut Vec<Neighbour>, behind: &mut Vec<Neighbour>, shown: Neighbour, place: usize) {
    let mut passed: Vec<_> = ahead.drain(..=place).take(place).collect();
    passed.reverse();
    passed.push(shown);
    behind.splice(..0, passed);
}
