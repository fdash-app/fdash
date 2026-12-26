//! The numbers of the lines that are loaded. A number belongs to a line of the file, however many rows it takes. It is
//! counted on from a line that is known; after a jump into the middle of a file the core is asked, which counts what lies
//! before (`line-numbers.ts` of the web app's text viewer).

use crate::scans::{FoundLine, ScanProgress, ScanQuestion, Scans};
use crate::layout::Layout;
use crate::window::{LaidBlock, TextWindow};

/// How long a place has to stay before its number is asked for: a drag passes many.
const SETTLE_MS: u64 = 150;
const LEAST_DIGITS: usize = 3;

#[derive(Debug, Default)]
pub struct LineNumbers {
    pub is_on: bool,
    /// The place and the question about it.
    asked: Option<(u64, u64)>,
    waiting: Option<(u64, u64)>,
    /// How many lines begin before a place, known from elsewhere.
    known: Option<(u64, u64)>,
    progress: Option<String>,
    /// Where counting failed: it is not tried again there.
    failed_at: Option<u64>,
    digits: usize,
}

impl LineNumbers {
    pub fn switch(&mut self, is_on: bool, scans: &mut Scans) {
        self.stop(scans);
        *self = Self {
            is_on,
            ..Self::default()
        };
    }

    pub fn stop(&mut self, scans: &mut Scans) {
        if let Some((_, scan)) = self.asked.take() {
            scans.cancel(scan);
        }
        self.waiting = None;
        self.progress = None;
    }

    pub fn owns(&self, scan: u64) -> bool {
        self.asked.is_some_and(|(_, asked)| asked == scan)
    }

    pub fn due(&self) -> Option<u64> {
        self.waiting.map(|(_, due)| due)
    }

    /// How many columns the numbers take; 0 without them.
    pub fn columns(&self) -> usize {
        if self.is_on {
            self.digits.max(LEAST_DIGITS) + 2
        } else {
            0
        }
    }

    /// The line that begins at `byte` has this number.
    pub fn learn(&mut self, line: FoundLine) {
        self.known = Some((line.byte, line.line.saturating_sub(1)));
    }

    /// Works out what follows from what is known, and asks for the rest.
    pub fn look(
        &mut self,
        window: &mut TextWindow<impl Layout>,
        start: u64,
        end: u64,
        now: u64,
        scans: &mut Scans,
    ) {
        let Some(first) = window.blocks.front().map(|laid| laid.block.from) else {
            return;
        };
        if !self.is_on {
            return;
        }
        if first <= start
            && let Some(block) = window.blocks.front_mut()
        {
            block.before = Some(0);
        }
        if let Some((byte, before)) = self.known
            && let Some(laid) = holder(window, byte)
        {
            self.known = None;
            laid.before = Some(before.saturating_sub(beginning(laid, byte)));
        }
        if window.blocks.iter().any(|laid| laid.before.is_some()) {
            self.stop(scans);
            spread(window);
            self.widen(window, end);
            return;
        }
        let is_loaded = |byte: u64| window.blocks.iter().any(|laid| laid.block.from == byte);
        if self.asked.is_some_and(|(byte, _)| is_loaded(byte)) || self.failed_at == Some(first) {
            return;
        }
        match self.waiting.filter(|(byte, _)| *byte == first) {
            Some((_, due)) if now >= due => {
                self.stop(scans);
                let scan = scans.ask(ScanQuestion::LineAt(first), window.encoding());
                self.asked = Some((first, scan));
                self.progress = Some(ScanProgress::Waiting.text("Counting lines"));
            }
            Some(_) => {}
            None => {
                self.stop(scans);
                self.waiting = Some((first, now + SETTLE_MS));
            }
        }
        self.widen(window, end);
    }

    pub fn answered(&mut self, found: FoundLine, window: &mut TextWindow<impl Layout>) {
        let Some((byte, _)) = self.asked.take() else {
            return;
        };
        self.progress = None;
        let mut blocks = window.blocks.iter_mut();
        if let Some(laid) = blocks.find(|laid| laid.block.from == byte) {
            // The rest of a long line belongs to a line that began before.
            let starts = laid.block.edge().starts_line;
            laid.before = Some(found.line - u64::from(starts && found.line > 0));
        }
    }

    pub fn failed(&mut self) {
        if let Some((byte, _)) = self.asked.take() {
            self.failed_at = Some(byte);
            self.progress = Some("Lines not counted".to_owned());
        }
    }

    pub fn progressed(&mut self, progress: ScanProgress) {
        self.progress = Some(progress.text("Counting lines"));
    }

    /// What the header says: the line at the top, or how far counting is.
    pub fn detail(&self, window: &TextWindow<impl Layout>) -> Option<String> {
        if !self.is_on {
            return None;
        }
        let line = window.block_of(window.top()).and_then(|laid| {
            Some(laid.before? + beginning(laid, window.top() + 1))
        });
        match line {
            Some(line) => Some(format!("Line {}", crate::sizes::count(line))),
            None => self.progress.clone(),
        }
    }

    /// The column gets wider for more digits, never narrower: the text beside it would jump.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss,
        reason = "a number of lines, of which only the digits count"
    )]
    fn widen(&mut self, window: &TextWindow<impl Layout>, end: u64) {
        let lines: u64 = window
            .blocks
            .iter()
            .map(|laid| laid.block.beginning())
            .sum();
        // As many as the file has when all of it is like the loaded part, so that it seldom has to widen later.
        let likely = end as f64 / window.loaded().max(1) as f64 * lines as f64;
        let last = window.blocks.back();
        let known = last.map_or(0, |last| {
            last.before.unwrap_or_default() + last.block.beginning()
        });
        let digits = known.max(likely.ceil() as u64).to_string().len();
        self.digits = self.digits.max(digits);
    }
}

/// The loaded block in which a line begins at `byte`.
fn holder(window: &mut TextWindow<impl Layout>, byte: u64) -> Option<&mut LaidBlock> {
    let mut blocks = window.blocks.iter_mut();
    blocks.find(|laid| {
        let mut lines = laid.block.lines.iter();
        lines.any(|line| line.starts_line && line.from == byte)
    })
}

/// How many lines of the file begin in a block before `byte`.
pub fn beginning(laid: &LaidBlock, byte: u64) -> u64 {
    let lines = laid.block.lines.iter();
    let before = lines.take_while(|line| line.from < byte);
    before.filter(|line| line.starts_line).count() as u64
}

/// From a block that is known to all the others.
fn spread(window: &mut TextWindow<impl Layout>) {
    let Some(from) = window.blocks.iter().position(|laid| laid.before.is_some()) else {
        return;
    };
    let mut before = None;
    for laid in window.blocks.iter_mut().take(from + 1).rev() {
        if let Some(behind) = before {
            laid.before = Some(u64::saturating_sub(behind, laid.block.beginning()));
        }
        before = laid.before;
    }
    for laid in &mut window.blocks {
        laid.before = before;
        before = before.map(|before| before + laid.block.beginning());
    }
}
