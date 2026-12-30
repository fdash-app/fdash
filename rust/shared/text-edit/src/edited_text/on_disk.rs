//! What an edited text knows of its file on the disk: that it was saved, or that another program wrote it meanwhile.

use fdash_file_changes::{Changes, StepError, sha256};

use super::{EditStep, EditedText};
use crate::groups::Groups;
use crate::one_step::one_step;

impl EditedText {
    /// The file on the disk has the text as it was after the step `number` now. Undo goes on over it.
    pub fn saved(&mut self, number: u64) -> Result<(), StepError> {
        self.saved = if number == self.last_number() {
            self.bytes.clone()
        } else {
            self.changes.saved(number)?.original().to_vec()
        };
        self.digest = sha256(&self.saved);
        self.groups.end();
        Ok(())
    }

    /// The whole change since the save up to the step `number`, or since the file was opened, as one step instead of all of them,
    /// numbered as the last one.
    pub fn as_one_step(&self) -> EditStep {
        let step = one_step(&self.saved, &self.bytes, self.last_number());
        let encoding = (!self.recodings.is_empty()).then(|| self.encoding());
        EditStep { step, encoding }
    }

    /// The step after which the text was that of `file`: `saved`, the one the file was opened or saved with last, or the latest one since.
    /// None when it was never so.
    pub fn step_of(&self, file: &[u8], saved: u64) -> Option<u64> {
        if self.saved == file {
            return Some(saved);
        }
        if self.bytes == file {
            return Some(self.last_number());
        }
        let mut then = self.changes.saved(saved).ok()?;
        let later = then.steps().to_vec();
        then = Changes::new(then.original().to_vec(), saved);
        let mut found = None;
        for step in later {
            let number = step.number;
            then.apply(step).ok()?;
            if then.len() == file.len() as u64 && then.bytes() == file {
                found = Some(number);
            }
        }
        found
    }

    /// The SHA-256 of the text as it was after the step `number`; none for one that nobody knows any more.
    pub fn digest_after(&self, number: u64) -> Option<[u8; 32]> {
        if number == self.last_number() {
            return Some(sha256(&self.bytes));
        }
        let then = self.changes.saved(number).ok()?;
        Some(sha256(then.original()))
    }

    /// Another program wrote `file` meanwhile, and the user keeps the text. It is a change of that file now, made in one step, and an undo
    /// leads to the file. The numbers go on. None when the file has just this text.
    pub fn keep_over(&mut self, file: Vec<u8>) -> Option<EditStep> {
        let number = self.last_number();
        let own = one_step(&file, &self.bytes, number + 1);
        let is_same = file == self.bytes;
        // It is read as the text is, so that the bytes mean the same.
        let mut kept = Self::open(file, &self.charset, number, Vec::new()).ok()?;
        kept.groups = Groups::new(own.group);
        kept.line_ends = self.line_ends;
        if !is_same {
            kept.changes.apply(own.clone()).ok()?;
        }
        kept.bytes.clone_from(&self.bytes);
        kept.letters.clone_from(&self.letters);
        kept.mark = self.mark;
        *self = kept;
        (!is_same).then_some(EditStep {
            step: own,
            encoding: None,
        })
    }
}
