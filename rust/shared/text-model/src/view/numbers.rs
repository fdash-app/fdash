//! The numbers of the lines that are loaded. A number belongs to a line of the file, however many rows it takes. It
//! is counted on from a line that is known; after a jump into the middle of a file the core is asked, which counts
//! what lies before.

use super::loaded::{Loaded, LoadedBlock};
use crate::reader::{FoundLine, ScanProgress, ScanQuestion, Scans};

/// How long a place has to stay before its number is asked for: a drag passes many.
const SETTLE_MS: u64 = 150;
const LEAST_DIGITS: usize = 3;

/// The number of the line at the top of what is seen, or why it is not there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopLine {
    Line(u64),
    Counting(ScanProgress),
    /// Counting failed.
    NotCounted,
}

#[derive(Debug, Default)]
pub(crate) struct LineNumbers {
    pub is_on: bool,
    /// The place and the question about it.
    asked: Option<(u64, u64)>,
    waiting: Option<(u64, u64)>,
    /// How many lines begin before a place, known from elsewhere.
    known: Option<(u64, u64)>,
    progress: Option<TopLine>,
    /// Where counting failed: it is not tried again there.
    failed_at: Option<u64>,
    digits: usize,
}

impl LineNumbers {
    pub(crate) fn switch(&mut self, is_on: bool, scans: &mut Scans) {
        self.stop(scans);
        *self = Self {
            is_on,
            ..Self::default()
        };
    }

    pub(crate) fn stop(&mut self, scans: &mut Scans) {
        if let Some((_, scan)) = self.asked.take() {
            scans.cancel(scan);
        }
        self.waiting = None;
        self.progress = None;
    }

    pub(crate) fn owns(&self, scan: u64) -> bool {
        self.asked.is_some_and(|(_, asked)| asked == scan)
    }

    pub(crate) fn due(&self) -> Option<u64> {
        self.waiting.map(|(_, due)| due)
    }

    /// How many columns the numbers take; 0 without them.
    pub(crate) fn columns(&self) -> usize {
        if self.is_on {
            self.digits.max(LEAST_DIGITS) + 2
        } else {
            0
        }
    }

    /// The line that begins at `byte` has this number.
    pub(crate) fn learn(&mut self, line: FoundLine) {
        self.known = Some((line.byte, line.line.saturating_sub(1)));
    }

    /// Works out what follows from what is known, and asks for the rest.
    pub(crate) fn look(
        &mut self,
        loaded: &mut Loaded,
        start: u64,
        end: u64,
        now: u64,
        scans: &mut Scans,
    ) {
        let Some(first) = loaded.blocks.front().map(|part| part.block.from) else {
            // The text is empty now: the place that waited is no more.
            self.waiting = None;
            return;
        };
        if !self.is_on {
            return;
        }
        if first <= start
            && let Some(block) = loaded.blocks.front_mut()
        {
            block.before = Some(0);
        }
        if let Some((byte, before)) = self.known
            && let Some(block) = holder(loaded, byte)
        {
            self.known = None;
            block.before = Some(before.saturating_sub(beginning(block, byte)));
        }
        if loaded.blocks.iter().any(|block| block.before.is_some()) {
            self.stop(scans);
            spread(loaded);
            self.widen(loaded, end);
            return;
        }
        let is_loaded = |byte: u64| loaded.blocks.iter().any(|part| part.block.from == byte);
        if self.asked.is_some_and(|(byte, _)| is_loaded(byte)) || self.failed_at == Some(first) {
            // Nor does a place wait that was only passed.
            self.waiting = None;
            return;
        }
        match self.waiting.filter(|(byte, _)| *byte == first) {
            Some((_, due)) if now >= due => {
                self.stop(scans);
                let scan = scans.ask(ScanQuestion::LineAt(first));
                self.asked = Some((first, scan));
                self.progressed(ScanProgress::Waiting);
            }
            Some(_) => {}
            None => {
                self.stop(scans);
                self.waiting = Some((first, now + SETTLE_MS));
            }
        }
        self.widen(loaded, end);
    }

    pub(crate) fn answered(&mut self, found: FoundLine, loaded: &mut Loaded) {
        let Some((byte, _)) = self.asked.take() else {
            return;
        };
        self.progress = None;
        let mut blocks = loaded.blocks.iter_mut();
        if let Some(block) = blocks.find(|part| part.block.from == byte) {
            // The rest of a long line belongs to a line that began before.
            let starts = block.block.edge().starts_line;
            block.before = Some(found.line - u64::from(starts && found.line > 0));
        }
    }

    pub(crate) fn failed(&mut self) {
        if let Some((byte, _)) = self.asked.take() {
            self.failed_at = Some(byte);
            self.progress = Some(TopLine::NotCounted);
        }
    }

    pub(crate) fn progressed(&mut self, progress: ScanProgress) {
        self.progress = Some(TopLine::Counting(progress));
    }

    /// The line at the top, or how far counting is; nothing while the numbers are off.
    pub(crate) fn top(&self, loaded: &Loaded) -> Option<TopLine> {
        if !self.is_on {
            return None;
        }
        let line = loaded
            .block_of(loaded.seen.0)
            .and_then(|block| Some(block.before? + beginning(block, loaded.seen.0 + 1)));
        line.map(TopLine::Line).or(self.progress)
    }

    /// The column gets wider for more digits, never narrower: the text beside it would jump.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss,
        reason = "a number of lines, of which only the digits count"
    )]
    fn widen(&mut self, loaded: &Loaded, end: u64) {
        let lines: u64 = loaded
            .blocks
            .iter()
            .map(|part| part.block.beginning())
            .sum();
        // As many as the file has when all of it is like the loaded part, so that it seldom has to widen later.
        let likely = end as f64 / loaded.bytes().max(1) as f64 * lines as f64;
        let last = loaded.blocks.back();
        let known = last.map_or(0, |last| {
            last.before.unwrap_or_default() + last.block.beginning()
        });
        let digits = known.max(likely.ceil() as u64).to_string().len();
        self.digits = self.digits.max(digits);
    }
}

/// The loaded block in which a line begins at `byte`.
fn holder(loaded: &mut Loaded, byte: u64) -> Option<&mut LoadedBlock> {
    let mut blocks = loaded.blocks.iter_mut();
    blocks.find(|part| {
        let mut lines = part.block.lines.iter();
        lines.any(|line| line.starts_line && line.from == byte)
    })
}

/// How many lines of the file begin in a block before `byte`.
pub(crate) fn beginning(part: &LoadedBlock, byte: u64) -> u64 {
    let lines = part.block.lines.iter();
    let before = lines.take_while(|line| line.from < byte);
    before.filter(|line| line.starts_line).count() as u64
}

/// From a block that is known to all the others.
fn spread(loaded: &mut Loaded) {
    let Some(from) = loaded
        .blocks
        .iter()
        .position(|block| block.before.is_some())
    else {
        return;
    };
    let mut before = None;
    for block in loaded.blocks.iter_mut().take(from + 1).rev() {
        if let Some(behind) = before {
            block.before = Some(u64::saturating_sub(behind, block.block.beginning()));
        }
        before = block.before;
    }
    for block in &mut loaded.blocks {
        block.before = before;
        before = before.map(|before| before + block.block.beginning());
    }
}
