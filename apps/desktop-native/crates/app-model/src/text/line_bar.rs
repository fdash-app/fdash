//! "Go to line": the core tells where a line begins, which counts the lines before it (`go-to-line.ts` of the web app's
//! text viewer).

use super::encoding::TextEncoding;
use super::scans::{FoundLine, ScanProgress, ScanQuestion, Scans};
use crate::format::count;

const COUNTING: &str = "Counting lines";

#[derive(Debug, Default)]
pub struct LineBar {
    pub text: String,
    outcome: String,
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
    pub fn outcome(&self) -> &str {
        &self.outcome
    }

    pub fn is_busy(&self) -> bool {
        self.asked.is_some()
    }

    pub fn owns(&self, scan: u64) -> bool {
        self.asked.is_some_and(|(asked, _)| asked == scan)
    }

    pub fn go(&mut self, encoding: TextEncoding, scans: &mut Scans) {
        self.end(scans);
        let Some(line) = typed_line(&self.text) else {
            "Type the number of a line.".clone_into(&mut self.outcome);
            return;
        };
        self.asked = Some((scans.ask(ScanQuestion::StartOfLine(line), encoding), line));
        self.outcome = ScanProgress::Waiting.text(COUNTING);
    }

    pub fn end(&mut self, scans: &mut Scans) {
        if let Some((scan, _)) = self.asked.take() {
            scans.cancel(scan);
        }
        self.outcome.clear();
    }

    pub fn stop(&mut self, scans: &mut Scans) {
        self.end(scans);
        "Stopped".clone_into(&mut self.outcome);
    }

    /// The line is found; `true` when it is the wanted one, not the last of a file with fewer.
    pub fn answered(&mut self, found: FoundLine) -> bool {
        let wanted = self.asked.take().map(|(_, line)| line);
        let lines = count(found.lines.unwrap_or(found.line));
        self.outcome = format!("The file has {lines} lines.");
        wanted == Some(found.line)
    }

    pub fn progressed(&mut self, progress: ScanProgress) {
        self.outcome = progress.text(COUNTING);
    }

    pub fn failed(&mut self, message: &str) {
        self.asked = None;
        self.outcome = format!("Could not count the lines: {message}");
    }
}
