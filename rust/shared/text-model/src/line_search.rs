//! Finding a line by its number: the core tells where it begins, which counts the lines before it.

use crate::encoding::TextEncoding;
use crate::scans::{FoundLine, ScanProgress, ScanQuestion, Scans};

/// How the way to a line goes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum LineState {
    /// No line is looked for.
    #[default]
    Unknown,
    Counting(ScanProgress),
    /// It is gone to; the last one of a text with fewer.
    Found {
        /// How many lines the text has, as far as they were counted.
        lines: u64,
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
}

impl LineSearch {
    pub(crate) fn state(&self) -> &LineState {
        &self.state
    }

    pub(crate) fn owns(&self, scan: u64) -> bool {
        self.asked.is_some_and(|(asked, _)| asked == scan)
    }

    /// Looks for a line; the first is 1.
    pub(crate) fn find(&mut self, line: u64, encoding: TextEncoding, scans: &mut Scans) {
        self.end(scans);
        self.asked = Some((scans.ask(ScanQuestion::StartOfLine(line), encoding), line));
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

    pub(crate) fn answered(&mut self, found: FoundLine) {
        let wanted = self.asked.take().map(|(_, line)| line);
        self.state = LineState::Found {
            lines: found.lines.unwrap_or(found.line),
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
