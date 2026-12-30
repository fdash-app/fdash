//! A text that is edited: its letters, its bytes and the steps between them.

use fdash_file_changes::{Changes, Step, StepError, StepKind, sha256};
use fdash_text_model::{Charset, TextEncoding};

use crate::difference::difference;
use crate::groups::{Change, Groups};
use crate::letters::{Letters, mark_length};
use crate::line_ends::{LineEnd, LineEnds};
use crate::one_step::one_step;
use crate::places::{Place, place_of, start_of_line};
use crate::utf8::in_utf8;

/// A step to keep, with the encoding of the text from it on when that is another one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditStep {
    pub step: Step,
    pub encoding: Option<TextEncoding>,
}

/// How a text came to be what it is after an input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Typed {
    /// Where the cursor is after it, in units.
    pub caret: usize,
    /// Names the letters that are being composed: the same number until they are done.
    pub composition: Option<u64>,
}

/// A step that changed the encoding.
#[derive(Debug, Clone)]
struct Recoding {
    group: u64,
    /// The one before it.
    from: Charset,
}

#[derive(Debug, Clone)]
pub struct EditedText {
    charset: Charset,
    /// The bytes of the byte order mark, which is no letter.
    mark: usize,
    letters: Letters,
    bytes: Vec<u8>,
    /// All steps since the text was opened, also those that were saved: undo goes back over a save.
    changes: Changes,
    recodings: Vec<Recoding>,
    groups: Groups,
    line_ends: LineEnds,
    /// The bytes that the file on the disk has.
    saved: Vec<u8>,
    digest: [u8; 32],
    /// The letters before an undo took those away that the encoding lacks. Only as long as nothing else changed.
    with_lacking: Option<Letters>,
}

impl EditedText {
    /// `original` and `charset`: the file as the steps begin from it. `number`: that of the step the original stands for.
    /// `steps`: those that were kept since. An encoding of a step has to be known without a table, or be that of the original.
    pub fn open(
        original: Vec<u8>,
        charset: &Charset,
        number: u64,
        steps: Vec<EditStep>,
    ) -> Result<Self, StepError> {
        let mark = mark_length(&original, charset);
        let letters = Letters::read(&original, charset);
        let text = original.get(mark..).unwrap_or_default();
        let line_ends = LineEnds::count(&letters, text, charset);
        let newest = steps.iter().map(|kept| kept.step.group).max();
        let mut opened = Self {
            charset: charset.clone(),
            mark,
            letters,
            bytes: original.clone(),
            changes: Changes::new(original.clone(), number),
            recodings: Vec::new(),
            groups: Groups::new(newest.unwrap_or_default()),
            line_ends,
            digest: sha256(&original),
            saved: original,
            with_lacking: None,
        };
        let has_steps = !steps.is_empty();
        for EditStep { step, encoding } in steps {
            let number = step.number;
            if let Some(encoding) = encoding {
                let own = (charset.encoding() == encoding).then_some(charset);
                let to = own.cloned().or_else(|| Charset::of(encoding));
                opened.recode(&step, to.ok_or(StepError::Unknown { number })?);
            }
            opened.changes.apply(step)?;
        }
        if has_steps {
            opened.bytes = opened.changes.bytes();
            opened.read_again();
        }
        Ok(opened)
    }

    /// The text as units of UTF-16.
    pub fn units(&self) -> &[u16] {
        self.letters.units()
    }

    /// The text as it goes to the file.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub const fn encoding(&self) -> TextEncoding {
        self.charset.encoding()
    }

    /// The line end that is written for a new line.
    pub fn line_end(&self) -> LineEnd {
        self.line_ends.most()
    }

    /// Whether the file had more than one kind of line ends when it was opened.
    pub fn has_mixed_line_ends(&self) -> bool {
        self.line_ends.is_mixed()
    }

    pub fn last_number(&self) -> u64 {
        self.changes.last_number()
    }

    /// Whether the text is another one than the file has.
    pub fn is_changed(&self) -> bool {
        self.letters.has_lacking() || self.bytes != self.saved
    }

    pub fn can_undo(&self) -> bool {
        self.letters.has_lacking() || self.changes.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.with_lacking.is_some() || self.changes.can_redo()
    }

    /// Letters of the text that its encoding lacks, each once. They are in the text but in no step, so they are lost with a save.
    pub fn lacking(&self) -> Vec<char> {
        let mut lacking = Vec::new();
        for letter in char::decode_utf16(self.letters.lacking()) {
            let letter = letter.unwrap_or(char::REPLACEMENT_CHARACTER);
            if !lacking.contains(&letter) {
                lacking.push(letter);
            }
        }
        lacking
    }

    /// The SHA-256 of the file on the disk, as far as it is known here.
    pub const fn saved_digest(&self) -> &[u8; 32] {
        &self.digest
    }

    pub fn place_of(&self, unit: usize) -> Place {
        place_of(self.units(), unit)
    }

    /// The unit a line begins with, counted from 1; that of the last line for a higher number.
    pub fn start_of_line(&self, line: usize) -> usize {
        start_of_line(self.units(), line)
    }

    /// Takes the whole text after an input. Gives the step to keep; none when the file would have the same bytes, as for a letter that
    /// the encoding lacks.
    pub fn typed(&mut self, after: &[u16], how: Typed) -> Option<EditStep> {
        let found = difference(self.units(), after, how.caret)?;
        let group = self.groups.of(Change {
            start: found.went.start,
            went: self
                .letters
                .units()
                .get(found.went.clone())
                .unwrap_or_default(),
            came: after.get(found.came.clone()).unwrap_or_default(),
            composition: how.composition,
        });
        let (found, letters, came) = self.written(found, after);
        let at = self.mark + self.letters.bytes_in(0..found.went.start);
        let went = self.letters.bytes_in(found.went.clone());
        self.letters.splice(found.went, &letters);
        self.with_lacking = None;
        (self.bytes.get(at..at + went) != Some(came.as_slice()))
            .then(|| self.step(at, went, came, group, None))
    }

    /// Takes the last group back. None: there is nothing to take back. The letters that the encoding lacks go first, as they are in no step.
    pub fn undo(&mut self) -> Option<Turned> {
        if self.letters.has_lacking() {
            let kept = self.letters.without_lacking();
            let caret = common_beginning(self.units(), kept.units());
            self.with_lacking = Some(std::mem::replace(&mut self.letters, kept));
            self.groups.end();
            return Some(Turned {
                steps: Vec::new(),
                caret,
            });
        }
        let steps = self.changes.undo_steps();
        self.turn(steps)
    }

    /// Does again what was undone last.
    pub fn redo(&mut self) -> Option<Turned> {
        if let Some(letters) = self.with_lacking.take() {
            let caret = common_beginning(self.units(), letters.units());
            self.letters = letters;
            return Some(Turned {
                steps: Vec::new(),
                caret,
            });
        }
        let steps = self.changes.redo_steps();
        self.turn(steps)
    }

    /// Writes the whole text as UTF-8 without a mark, which has every letter; line ends stay. None when it is UTF-8.
    pub fn change_to_utf8(&mut self) -> Option<EditStep> {
        if self.charset == Charset::Utf8 {
            return None;
        }
        let text = self.bytes.get(self.mark..).unwrap_or_default();
        let (letters, came) = in_utf8(&self.letters, text, &self.charset);
        let group = self.groups.alone();
        self.letters = letters;
        self.mark = 0;
        self.with_lacking = None;
        Some(self.step(0, self.bytes.len(), came, group, Some(Charset::Utf8)))
    }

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

    /// Another program wrote `file` meanwhile, and the user keeps the text. It is a change of that file now, made in one step with the
    /// number 1, and an undo leads to the file. None when the file has just this text.
    pub fn keep_over(&mut self, file: Vec<u8>) -> Option<EditStep> {
        let own = one_step(&file, &self.bytes, 1);
        let is_same = file == self.bytes;
        // It is read as the text is, so that the bytes mean the same.
        let mut kept = Self::open(file, &self.charset, 0, Vec::new()).ok()?;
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

    pub(crate) const fn letters(&self) -> &Letters {
        &self.letters
    }

    pub(crate) const fn charset(&self) -> &Charset {
        &self.charset
    }

    pub(crate) const fn mark(&self) -> usize {
        self.mark
    }

    /// Makes a step that was typed. The letters are those after it already.
    fn step(
        &mut self,
        at: usize,
        went: usize,
        came: Vec<u8>,
        group: u64,
        to: Option<Charset>,
    ) -> EditStep {
        let step = Step {
            number: self.last_number() + 1,
            at: at as u64,
            went: went as u64,
            came,
            kind: StepKind::Typed,
            group,
        };
        let encoding = to.as_ref().map(Charset::encoding);
        if let Some(to) = to {
            self.recode(&step, to);
        }
        self.take(&step);
        EditStep { step, encoding }
    }

    /// Makes the steps of an undo or a redo, and reads the text from its bytes.
    fn turn(&mut self, steps: Vec<Step>) -> Option<Turned> {
        let last = steps.last()?;
        let end = last.at + last.came.len() as u64;
        let mut made = Vec::new();
        for step in steps {
            let of_group = |recoding: &&Recoding| recoding.group == step.group;
            let recoded = self.recodings.iter().rev().find(of_group);
            let to = recoded.map(|recoding| recoding.from.clone());
            let encoding = to.as_ref().map(Charset::encoding);
            if let Some(to) = to {
                self.recode(&step, to);
            }
            self.take(&step);
            made.push(EditStep { step, encoding });
        }
        self.read_again();
        self.groups.end();
        let end = usize::try_from(end).unwrap_or(usize::MAX);
        Some(Turned {
            steps: made,
            caret: self.letters.unit_at(end.saturating_sub(self.mark)),
        })
    }

    fn take(&mut self, step: &Step) {
        // Its number follows and its place is in the text, as it was made from them.
        let is_taken = self.changes.apply(step.clone()).is_ok();
        let [from, to] = [step.at, step.at + step.went].map(|at| usize::try_from(at).ok());
        if let (true, Some(from), Some(to)) = (is_taken, from, to) {
            self.bytes.splice(from..to, step.came.iter().copied());
        }
    }

    fn recode(&mut self, step: &Step, to: Charset) {
        let from = std::mem::replace(&mut self.charset, to);
        self.recodings.push(Recoding {
            group: step.group,
            from,
        });
    }

    fn read_again(&mut self) {
        self.mark = mark_length(&self.bytes, &self.charset);
        self.letters = Letters::read(&self.bytes, &self.charset);
        self.with_lacking = None;
    }
}

/// What an undo or a redo did. The text is to be drawn anew.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turned {
    pub steps: Vec<EditStep>,
    /// Where the cursor goes, in units.
    pub caret: usize,
}

fn common_beginning(before: &[u16], after: &[u16]) -> usize {
    let pairs = before.iter().zip(after);
    pairs.take_while(|(before, after)| before == after).count()
}
