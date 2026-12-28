//! Finding a line by its number: the core tells where it begins, which counts the lines before it.

use crate::reader::{FoundLine, ScanProgress, ScanQuestion, Scans};

/// How the way to a line goes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum LineState {
    /// No line is looked for.
    #[default]
    Unknown,
    Counting(ScanProgress),
    /// It is gone to; the last one of a text with fewer.
    Found {
        line: u64,
        /// How many lines the text has, once all of them were counted.
        lines: Option<u64>,
        is_wanted: bool,
    },
    Stopped,
    Failed(String),
}

#[derive(Debug, Default)]
pub(crate) struct LineSearch {
    state: LineState,
    /// The question and the line that was wanted.
    asked: Option<(u64, u64)>,
    /// The byte that was at the top while the lines are counted; nothing until the drawing said it.
    stands: Option<u64>,
}

impl LineSearch {
    pub(crate) fn state(&self) -> &LineState {
        &self.state
    }

    pub(crate) fn owns(&self, scan: u64) -> bool {
        self.asked.is_some_and(|(asked, _)| asked == scan)
    }

    /// Looks for a line; the first is 1. `stands`: the byte that is at the top, when the text stands there.
    pub(crate) fn find(&mut self, line: u64, stands: Option<u64>, scans: &mut Scans) {
        self.end(scans);
        self.asked = Some((scans.ask(ScanQuestion::StartOfLine(line)), line));
        self.stands = stands;
        self.progressed(ScanProgress::Waiting);
    }

    pub(crate) fn end(&mut self, scans: &mut Scans) {
        if let Some((scan, _)) = self.asked.take() {
            scans.cancel(scan);
        }
        self.state = LineState::Unknown;
    }

    pub(crate) fn stop(&mut self, scans: &mut Scans) {
        self.end(scans);
        self.state = LineState::Stopped;
    }

    /// Somebody goes elsewhere and is not to be pulled to the line any more. `is_on_the_way`: it is known where the line is, but
    /// the view is not there yet.
    pub(crate) fn leave(&mut self, is_on_the_way: bool, scans: &mut Scans) {
        match self.state {
            LineState::Counting(_) => self.stop(scans),
            LineState::Found { .. } if is_on_the_way => self.state = LineState::Unknown,
            _ => {}
        }
    }

    /// The bytes at the line cannot be read.
    pub(crate) fn missed(&mut self) {
        if matches!(self.state, LineState::Found { .. }) {
            self.state = LineState::Unknown;
        }
    }

    /// The view is brought elsewhere, but not by the reader.
    pub(crate) fn moved(&mut self) {
        self.stands = None;
    }

    /// Whether the reader scrolled away while the lines are counted; `top` is the first byte that is seen.
    pub(crate) fn is_left(&mut self, top: u64) -> bool {
        matches!(self.state, LineState::Counting(_))
            && self.stands.replace(top).is_some_and(|stood| stood != top)
    }

    pub(crate) fn answered(&mut self, found: FoundLine) {
        let wanted = self.asked.take().map(|(_, line)| line);
        self.state = LineState::Found {
            line: found.line,
            lines: found.lines,
            is_wanted: wanted == Some(found.line),
        };
    }

    pub(crate) fn progressed(&mut self, progress: ScanProgress) {
        self.state = LineState::Counting(progress);
    }

    pub(crate) fn failed(&mut self, message: &str) {
        self.asked = None;
        self.state = LineState::Failed(message.to_owned());
    }
}
