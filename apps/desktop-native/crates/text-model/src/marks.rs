//! The matches of a search in the text that is seen, asked for a few views around it (`found-marks.ts` of the web app's text
//! viewer).

use fdash_contracts::TEXT_MATCHES_MAX;

use crate::scans::{MatchesQuestion, Query, ScanQuestion, Scans, TextMatch};
use crate::search::Search;
use crate::layout::Layout;
use crate::window::TextWindow;

/// How far around the view matches are asked for, in views, so that not every step of scrolling asks.
const ASKED_VIEWS: f64 = 4.0;
/// More marks than this are not drawn: only lines of many KiB have so many near the view.
const MOST_MARKS: usize = 20_000;

/// The matches that begin in a part of the file.
#[derive(Debug, Clone, Default)]
struct Known {
    from: u64,
    to: u64,
    matches: Vec<TextMatch>,
}

#[derive(Debug)]
struct Asked {
    scan: u64,
    from: u64,
    to: u64,
    /// The first place that is kept of what is known.
    least: u64,
    goes_on: bool,
}

#[derive(Debug, Default)]
pub struct FoundMarks {
    known: Option<Known>,
    query: Query,
    /// Of the file `known` is of.
    size: u64,
    asked: Option<Asked>,
}

impl FoundMarks {
    pub fn owns(&self, scan: u64) -> bool {
        self.asked.as_ref().is_some_and(|asked| asked.scan == scan)
    }

    /// The matches that are known, in their order.
    pub fn matches(&self) -> &[TextMatch] {
        self.known.as_ref().map_or(&[], |known| &known.matches)
    }

    /// To be called when other text is seen or another match is the current one: asks for what is missing.
    pub fn look(&mut self, search: &Search, window: &TextWindow<impl Layout>, size: u64, scans: &mut Scans) {
        let current = search.current();
        if current.is_none() || *search.query() != self.query || size != self.size {
            if let Some(asked) = self.asked.take() {
                scans.cancel(asked.scan);
            }
            self.known = None;
            self.query = search.query().clone();
            self.size = size;
        }
        let Some(current) = current.filter(|_| self.asked.is_none()) else {
            return;
        };
        let height = window.height;
        // A match may begin before the first of these bytes.
        let from = window.byte_at(-height).saturating_sub(current.bytes);
        let to = window.byte_at(2.0 * height);
        let least = from.min(window.byte_at(-ASKED_VIEWS * height));
        let known = self.known.as_ref();
        let near = known.filter(|known| (known.from..=known.to).contains(&from));
        let (from, goes_on) = match near {
            None => (least, false),
            Some(known) if known.to < to && known.matches.len() < MOST_MARKS => (known.to, true),
            Some(_) => return,
        };
        let to = window.byte_at((1.0 + ASKED_VIEWS) * height);
        let question = ScanQuestion::Matches(MatchesQuestion {
            query: self.query.clone(),
            from: Some(from),
            to: Some(to),
            back: false,
            limit: TEXT_MATCHES_MAX,
        });
        let scan = scans.ask(question, window.encoding());
        self.asked = Some(Asked {
            scan,
            from,
            to,
            least,
            goes_on,
        });
    }

    /// Without an answer the marks are missing there; the search itself says what is wrong.
    pub fn answered(&mut self, matches: Vec<TextMatch>) {
        let Some(asked) = self.asked.take() else {
            return;
        };
        let is_full = matches.len() as u64 >= TEXT_MATCHES_MAX;
        let last = matches.last().filter(|_| is_full);
        let to = last.map_or(asked.to, |last| last.byte + last.bytes);
        let mut known = self.known.take().filter(|_| asked.goes_on);
        let known = known.get_or_insert_with(|| Known {
            from: asked.from,
            ..Known::default()
        });
        // Those far above the view are let go.
        known.from = known.from.max(asked.least);
        known.matches.retain(|found| found.byte >= asked.least);
        known.matches.extend(matches);
        known.to = to;
        self.known = Some(std::mem::take(known));
    }
}
