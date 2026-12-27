//! "Go to line": the core tells where a line begins, which counts the lines before it (`go-to-line.ts` of the web app's
//! text viewer).

use crate::encoding::TextEncoding;
use crate::said::{Said, SaidKey, count, failed, said, said_with};
use crate::scans::{FoundLine, ScanProgress, ScanQuestion, Scans};

#[derive(Debug, Default)]
pub(crate) struct LineBar {
    pub text: String,
    outcome: Option<Said>,
    /// The question and the line that was wanted.
    asked: Option<(u64, u64)>,
}

/// The number typed; nothing when it is none. Spaces and separators of thousands are let pass.
pub fn typed_line(typed: &str) -> Option<u64> {
    let is_separator = |character: &char| character.is_whitespace() || ".,'".contains(*character);
    let digits: String = typed.chars().filter(|each| !is_separator(each)).collect();
    let is_number = (1..=15).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit());
    let line: u64 = digits.parse().ok().filter(|_| is_number)?;
    Some(line.max(1))
}

impl LineBar {
    pub(crate) fn outcome(&self) -> Option<&Said> {
        self.outcome.as_ref()
    }

    pub(crate) fn is_busy(&self) -> bool {
        self.asked.is_some()
    }

    pub(crate) fn owns(&self, scan: u64) -> bool {
        self.asked.is_some_and(|(asked, _)| asked == scan)
    }

    pub(crate) fn go(&mut self, encoding: TextEncoding, scans: &mut Scans) {
        self.end(scans);
        let Some(line) = typed_line(&self.text) else {
            self.outcome = Some(said(SaidKey::TypeNumber));
            return;
        };
        self.asked = Some((scans.ask(ScanQuestion::StartOfLine(line), encoding), line));
        self.progressed(ScanProgress::Waiting);
    }

    pub(crate) fn end(&mut self, scans: &mut Scans) {
        if let Some((scan, _)) = self.asked.take() {
            scans.cancel(scan);
        }
        self.outcome = None;
    }

    pub(crate) fn stop(&mut self, scans: &mut Scans) {
        self.end(scans);
        self.outcome = Some(said(SaidKey::Stopped));
    }

    /// The line is found; `true` when it is the wanted one, not the last of a file with fewer.
    pub(crate) fn answered(&mut self, found: FoundLine) -> bool {
        let wanted = self.asked.take().map(|(_, line)| line);
        let lines = count(found.lines.unwrap_or(found.line));
        self.outcome = Some(said_with(SaidKey::Lines, [("lines", lines)]));
        wanted == Some(found.line)
    }

    pub(crate) fn progressed(&mut self, progress: ScanProgress) {
        self.outcome = Some(progress.said(SaidKey::CountingLines, SaidKey::CountingLinesAt));
    }

    pub(crate) fn failed(&mut self, message: &str) {
        self.asked = None;
        self.outcome = Some(failed(SaidKey::CountFailed, message));
    }
}
