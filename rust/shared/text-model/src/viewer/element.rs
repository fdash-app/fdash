//! The text as an element of a described screen: a plugin says what is looked for, whether the end stays in view and where to go,
//! and is told how the view is. No panel is open there.

use fdash_contracts::{
    ScreenTextAct, ScreenTextLine, ScreenTextNews, ScreenTextRange, ScreenTextSearch,
    ScreenTextSearchFailed, ScreenTextSearchFound, ScreenTextSearchSearching, TextArrivalDto,
    TextArrivalNowhere, TextArrivalThere, TextEncodingDto,
};

use super::TextViewer;
use crate::reader::TextEncoding;
use crate::view::{LineState, MatchCount, SearchState, TopLine};

#[derive(Debug, Default)]
pub(crate) struct Element {
    /// The plugin wants the end in view, whether or not that goes on just now.
    is_following: bool,
    /// The number of the line at the place.
    line: Option<u64>,
    /// How the search goes. In the first moments of one it is what it was.
    search: Option<ScreenTextSearch>,
    /// The line that is gone to.
    wanted: Option<u64>,
}

const fn encoding_of(encoding: TextEncoding) -> TextEncodingDto {
    match encoding {
        TextEncoding::Utf8 => TextEncodingDto::Utf8,
        TextEncoding::Utf16Le => TextEncodingDto::Utf16le,
        TextEncoding::Utf16Be => TextEncodingDto::Utf16be,
        TextEncoding::Windows1252 => TextEncodingDto::Windows1252,
    }
}

fn found(matches: MatchCount) -> ScreenTextSearchFound {
    let (number, count, percent) = match matches {
        MatchCount::Unknown | MatchCount::NotCounted => (None, None, None),
        MatchCount::Counting(progress) => (None, None, progress.percent()),
        MatchCount::Known { all, number } => (number, Some(all), None),
    };
    ScreenTextSearchFound {
        number,
        count,
        percent,
    }
}

impl TextViewer {
    /// What is looked for; nothing when the search is over. A small text goes to the next match a little later. One that is not shown
    /// yet stays where it was left, and is searched when it is asked for a match.
    pub fn search_for(&mut self, text: Option<&str>, match_case: bool) {
        let Some(text) = text else {
            self.find_bar.edited("");
            self.at().select_found();
            self.look_for();
            return;
        };
        let was = (self.find_bar.text.clone(), self.find_bar.match_case);
        self.find_bar.edited(text);
        self.find_bar.match_case = match_case;
        if was != (self.find_bar.text.clone(), match_case) {
            self.look_for();
            let goes = self.view().is_shown() && self.text.is_small();
            self.find_bar.wait(goes, self.now);
        }
    }

    /// The end stays in view while the text grows.
    pub fn set_follow(&mut self, is_on: bool) {
        if is_on == self.element.is_following {
            return;
        }
        self.element.is_following = is_on;
        if is_on {
            self.follow_again();
        } else {
            self.follow.stop();
            self.at().pause(false);
        }
    }

    /// Follows a file again that was away for too long.
    pub(super) fn follow_again(&mut self) {
        if !self.element.is_following || self.follow.is_on() {
            return;
        }
        self.follow.start(self.now);
        if self.view().is_shown() {
            self.at().show_end();
        } else {
            self.at().reopen_at_end();
        }
    }

    /// Does what a plugin asks for once.
    pub fn do_act(&mut self, act: &ScreenTextAct) {
        match act {
            ScreenTextAct::FindNext => self.find(false),
            ScreenTextAct::FindPrevious => self.find(true),
            ScreenTextAct::FindMatch(act) => {
                self.look_for();
                self.at().find_nth(act.number);
            }
            ScreenTextAct::StopSearch => self.at().stop_search(),
            ScreenTextAct::GoTo(act) => self.at().go_to(act.byte),
            ScreenTextAct::GoToLine(act) => {
                self.element.wanted = Some(act.line);
                self.at().go_to_line(act.line);
            }
            ScreenTextAct::GoToEnd => self.at().go_to_end(),
            ScreenTextAct::Select(act) => {
                let range = act.range.as_ref().map(|range| (range.from, range.to));
                self.at().select(range);
            }
        }
    }

    /// What came of going to a line, said once.
    pub fn take_arrival(&mut self) -> Option<TextArrivalDto> {
        let wanted = self.element.wanted?;
        let nowhere = |reason| TextArrivalDto::Nowhere(TextArrivalNowhere { reason });
        let arrival = match self.view().line_state() {
            LineState::Counting(_) => return None,
            LineState::Found { .. }
                if !self.view().is_quiet() && self.view().failure().is_none() =>
            {
                return None;
            }
            LineState::Found { lines, is_wanted } => {
                let (line, lines) = (if *is_wanted { wanted } else { *lines }, *lines);
                TextArrivalDto::There(TextArrivalThere {
                    at: ScreenTextLine { line, lines },
                })
            }
            LineState::Failed(why) => nowhere(Some(why.as_str().into())),
            LineState::Unknown | LineState::Stopped => nowhere(None),
        };
        self.element.wanted = None;
        Some(arrival)
    }

    pub(super) fn look_for_news(&mut self) {
        // The line belongs to the place, which is told once the text stands still.
        if self.seen().0 == self.place() {
            self.element.line = match self.view().top_line() {
                Some(TopLine::Line(line)) => Some(line),
                _ => None,
            };
        }
        let search = self.search_news();
        let is_new = matches!(search, Some(ScreenTextSearch::Searching(_)));
        if !is_new || self.find_bar.is_long() {
            self.element.search = search;
        }
    }

    /// How the view is, once something of the text is there to be seen.
    pub fn news(&self) -> Option<ScreenTextNews> {
        let selection = self.selected();
        self.view().is_shown().then(|| ScreenTextNews {
            place: self.place(),
            line: self.element.line,
            selection: selection.map(|(from, to)| ScreenTextRange { from, to }),
            search: self.element.search.clone(),
            size: self.text.end_of_file(),
            encoding: encoding_of(self.text.encoding()),
            is_binary: self.text.is_binary(),
            has_broken: self.view().has_broken(),
            is_small: self.text.is_small(),
        })
    }

    fn search_news(&self) -> Option<ScreenTextSearch> {
        if self.find_bar.text.is_empty() {
            return None;
        }
        let searching =
            |percent| ScreenTextSearch::Searching(ScreenTextSearchSearching { percent });
        Some(match self.view().search_state() {
            SearchState::Unknown if self.view().is_searching() || self.find_bar.is_waiting() => {
                searching(None)
            }
            SearchState::Unknown => ScreenTextSearch::Waiting,
            SearchState::Stopped => ScreenTextSearch::Stopped,
            SearchState::Searching(progress) => searching(progress.percent()),
            SearchState::Found(matches) => ScreenTextSearch::Found(found(*matches)),
            SearchState::NotFound => ScreenTextSearch::NotFound,
            SearchState::Failed(why) => ScreenTextSearch::Failed(ScreenTextSearchFailed {
                reason: why.as_str().into(),
            }),
        })
    }
}
