//! A changed file: the original, the steps since, and the text they give.

use std::fmt;

use crate::edit::Kept;
use crate::history::{Change, History, top_group};
use crate::segment::{Segment, Source, bytes_at};
use crate::step::{Step, StepError, StepKind};
use crate::table::Table;

/// The original of a file and the steps since. Every state of it comes from these two alone.
#[derive(Clone)]
pub struct Changes {
    original: Vec<u8>,
    /// The number of the step that the original stands for.
    base: u64,
    steps: Vec<Step>,
    /// The bytes that came with steps, which segments of the table and of the history point into.
    added: Vec<u8>,
    pub(crate) table: Table,
    history: History,
}

/// Only sizes: contents are never logged.
impl fmt::Debug for Changes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (length, last) = (self.len(), self.last_number());
        write!(formatter, "Changes({length} bytes, step {last})")
    }
}

impl Changes {
    /// `number`: that of the step the original stands for, 0 for a file that was never saved.
    pub fn new(original: Vec<u8>, number: u64) -> Self {
        let table = Table::new(Segment {
            source: Source::Original,
            start: 0,
            length: original.len() as u64,
        });
        Self {
            original,
            base: number,
            steps: Vec::new(),
            added: Vec::new(),
            table,
            history: History::default(),
        }
    }

    pub fn original(&self) -> &[u8] {
        &self.original
    }

    /// The length of the text.
    pub fn len(&self) -> u64 {
        self.table.length()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The text.
    pub fn bytes(&self) -> Vec<u8> {
        self.collect(self.table.segments())
    }

    /// The steps since the original.
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// The number of the last step, that of the original when there is none.
    pub fn last_number(&self) -> u64 {
        self.steps.last().map_or(self.base, |step| step.number)
    }

    /// Whether the text is made of anything but the original as it is. A letter typed in the place of the same one
    /// counts, an undo of everything does not.
    pub fn is_changed(&self) -> bool {
        let whole = self.original.len() as u64;
        let is_whole = |run: &Kept| run.length == whole;
        self.len() != whole || (whole > 0 && !self.kept().first().is_some_and(is_whole))
    }

    /// Makes one step. A refused one changes nothing.
    ///
    /// An undo or a redo is taken with any bytes, so that a list that begins after a save can be read. One that is
    /// not the next of [`Self::undo_steps`] or [`Self::redo_steps`] empties that stack, as what is below no longer
    /// fits; the step itself can still be taken back from the other one.
    pub fn apply(&mut self, step: Step) -> Result<(), StepError> {
        let expected = self.last_number().checked_add(1);
        let expected = expected.ok_or(StepError::TooLarge)?;
        if step.number != expected {
            let number = step.number;
            return Err(StepError::OutOfOrder { number, expected });
        }
        step.length_after(self.len())?;
        match step.kind {
            StepKind::Typed => self.type_step(&step),
            StepKind::Undo | StepKind::Redo => self.turn(&step),
        }
        self.steps.push(step);
        Ok(())
    }

    /// Whether there is a group to take back.
    pub const fn can_undo(&self) -> bool {
        !self.history.undo.is_empty()
    }

    /// Whether there is an undone group to do again.
    pub const fn can_redo(&self) -> bool {
        !self.history.redo.is_empty()
    }

    /// The steps that take back the last group, the newest step first, numbered as the next ones. They are not made.
    /// None when there is nothing to take back.
    pub fn undo_steps(&self) -> Vec<Step> {
        self.steps_of(&self.history.undo, StepKind::Undo)
    }

    /// The steps that do the last undone group again, like [`Self::undo_steps`].
    pub fn redo_steps(&self) -> Vec<Step> {
        self.steps_of(&self.history.redo, StepKind::Redo)
    }

    /// The changes after a save that holds the steps up to `number`: the text of then is the original, the later
    /// steps stay with their numbers. Undo and redo are those of the steps that stay.
    pub fn saved(&self, number: u64) -> Result<Self, StepError> {
        if number < self.base || number > self.last_number() {
            return Err(StepError::Unknown { number });
        }
        let (held, later): (Vec<_>, Vec<_>) = self
            .steps
            .iter()
            .cloned()
            .partition(|step| step.number <= number);
        let mut then = Self::new(self.original.clone(), self.base);
        held.into_iter().try_for_each(|step| then.apply(step))?;
        let mut saved = Self::new(then.bytes(), number);
        later.into_iter().try_for_each(|step| saved.apply(step))?;
        Ok(saved)
    }

    fn steps_of(&self, stack: &[Change], kind: StepKind) -> Vec<Step> {
        let numbers = (1..).map_while(|next| self.last_number().checked_add(next));
        numbers
            .zip(top_group(stack))
            .map(|(number, change)| Step {
                number,
                at: change.at,
                went: change.after,
                came: self.collect(&change.before),
                kind,
                group: change.group,
            })
            .collect()
    }

    fn type_step(&mut self, step: &Step) {
        let insert = self.add(&step.came);
        let removed = self.table.splice(step.at, step.went, &insert);
        self.history.undo.push(Change {
            group: step.group,
            at: step.at,
            before: removed,
            after: step.came.len() as u64,
        });
        self.history.redo.clear();
    }

    /// An undo or a redo.
    fn turn(&mut self, step: &Step) {
        let is_undo = step.kind == StepKind::Undo;
        let stack = if is_undo {
            &mut self.history.undo
        } else {
            &mut self.history.redo
        };
        let popped = stack.pop();
        let exact = popped.filter(|change| {
            change.group == step.group
                && change.at == step.at
                && change.after == step.went
                && self.collect(&change.before) == step.came
        });
        // The segments of before come back, so that bytes of the original are known as such again.
        let insert = if let Some(change) = exact {
            change.before
        } else {
            if is_undo {
                self.history.undo.clear();
            } else {
                self.history.redo.clear();
            }
            self.add(&step.came)
        };
        let removed = self.table.splice(step.at, step.went, &insert);
        let inverse = Change {
            group: step.group,
            at: step.at,
            before: removed,
            after: step.came.len() as u64,
        };
        if is_undo {
            self.history.redo.push(inverse);
        } else {
            self.history.undo.push(inverse);
        }
    }

    fn add(&mut self, came: &[u8]) -> Vec<Segment> {
        let segment = Segment {
            source: Source::Added,
            start: self.added.len() as u64,
            length: came.len() as u64,
        };
        self.added.extend_from_slice(came);
        (!came.is_empty()).then_some(segment).into_iter().collect()
    }

    fn collect<'a>(&self, segments: impl IntoIterator<Item = &'a Segment>) -> Vec<u8> {
        let mut bytes = Vec::new();
        for segment in segments {
            let from = match segment.source {
                Source::Original => &self.original,
                Source::Added => &self.added,
            };
            bytes.extend_from_slice(bytes_at(from, segment.start, segment.length));
        }
        bytes
    }
}
