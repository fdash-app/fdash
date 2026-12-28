//! The text as an element of a described screen: a plugin says what is looked for, whether the end stays in view and where to go,
//! and is told how the view is.

use fdash_contracts::{
    ScreenTextAct, ScreenTextCounting, ScreenTextLine, ScreenTextNews, ScreenTextRange,
    ScreenTextSearch, ScreenTextSearchFailed, ScreenTextSearchFound, ScreenTextSearchSearching,
    TextArrivalDto, TextArrivalNowhere, TextArrivalThere, TextEncodingDto,
};

use super::TextViewer;
use super::long::Long;
use crate::reader::TextEncoding;
use crate::view::{LineState, MatchCount, SearchState, TopLine, ViewFailure};

#[derive(Debug, Default)]
pub(crate) struct Element {
    /// The number of the line at the place.
    line: Option<u64>,
    /// How the search goes. In the first moments of one it is what it was.
    search: Option<ScreenTextSearch>,
    /// The size of the text that is shown, also once the file is another one.
    size: u64,
    /// Whoever asked for a line waits to hear of it.
    is_line_wanted: bool,
    /// The counting of the lines before it.
    pub(super) counting: Long,
    /// The text that was searched is another one now: a small one is searched again once it is shown.
    pub(super) searches_again: bool,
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
        is_uncounted: matches == MatchCount::NotCounted,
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
        let (was, was_case) = (self.find_bar.text.clone(), self.find_bar.match_case);
        self.find_bar.edited(text);
        self.find_bar.match_case = match_case;
        let is_same = was == self.find_bar.text;
        if is_same && was_case == match_case {
            return;
        }
        let is_shown = self.view().is_shown();
        // What was asked for in a large text is asked for again; what was only typed there still waits.
        if is_same && is_shown && !self.text.is_small() && self.was_asked_for() {
            self.find(false);
            return;
        }
        self.look_for();
        self.find_bar
            .wait(is_shown && self.text.is_small(), self.now);
    }

    /// Whether a search for what is typed has begun, and was not stopped.
    fn was_asked_for(&self) -> bool {
        !matches!(
            self.search_news(),
            None | Some(ScreenTextSearch::Waiting | ScreenTextSearch::Stopped)
        )
    }

    /// Forgets what was found of another text.
    fn look_for(&mut self) {
        let query = self.find_bar.take_query();
        self.at().look_for(query);
    }

    pub(super) fn find(&mut self, back: bool) {
        self.look_for();
        self.at().find(back);
    }

    /// The end stays in view while the text grows.
    pub fn set_follow(&mut self, is_on: bool) {
        if is_on == self.follow.is_on() {
            return;
        }
        if is_on {
            self.at().leave_line();
            self.follow.start(self.now);
            if self.view().is_shown() {
                self.at().show_end();
            } else {
                self.at().reopen_at_end();
            }
        } else {
            self.follow.stop();
            self.at().pause(false);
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
            ScreenTextAct::StopSearch => {
                self.at().stop_search();
                self.at().end_counting();
            }
            ScreenTextAct::GoTo(act) => self.at().go_to(act.byte),
            ScreenTextAct::GoToLine(act) => {
                self.element.is_line_wanted = true;
                self.at().go_to_line(act.line);
            }
            ScreenTextAct::GoToEnd => self.at().go_to_end(),
            ScreenTextAct::Select(act) => {
                let end = self.text.end_of_file();
                let range = act.range.as_ref().map(|range| {
                    let (from, to) = (range.from.min(range.to), range.from.max(range.to));
                    // How large the text is is known once it is shown.
                    let most = if self.view().is_shown() {
                        end
                    } else {
                        u64::MAX
                    };
                    (from.min(most), to.min(most))
                });
                self.at().select(range);
            }
        }
    }

    /// What came of going to a line, said once.
    pub fn take_arrival(&mut self) -> Option<TextArrivalDto> {
        if !self.element.is_line_wanted {
            return None;
        }
        let is_on_the_way = self.view().is_on_the_way();
        let nowhere = |reason| TextArrivalDto::Nowhere(TextArrivalNowhere { reason });
        let arrival = match self.view().line_state() {
            LineState::Counting(_) => return None,
            LineState::Found { .. } if is_on_the_way && self.view().failure().is_none() => {
                return None;
            }
            // Its bytes cannot be read: the failure of the view says why.
            LineState::Found { .. } if is_on_the_way => nowhere(None),
            LineState::Found { line, lines, .. } => TextArrivalDto::There(TextArrivalThere {
                at: ScreenTextLine {
                    line: *line,
                    lines: *lines,
                },
            }),
            LineState::Failed(why) => nowhere(Some(why.as_str().into())),
            LineState::Unknown | LineState::Stopped => nowhere(None),
        };
        self.element.is_line_wanted = false;
        Some(arrival)
    }

    /// Whether the plugin's search shows what it found, or that there is nothing. Who went on from the match is not taken back to one.
    pub(super) fn is_searched(&self) -> bool {
        let (top, bottom) = self.seen();
        match self.element.search {
            Some(ScreenTextSearch::Found(_)) => {
                let found = self.view().found();
                found.is_some_and(|found| (top..bottom).contains(&found.byte))
            }
            Some(
                ScreenTextSearch::NotFound
                | ScreenTextSearch::Searching(_)
                | ScreenTextSearch::Failed(_),
            ) => true,
            Some(ScreenTextSearch::Waiting | ScreenTextSearch::Stopped) | None => false,
        }
    }

    /// Searches a small text as it is now.
    pub(super) fn search_again(&mut self) {
        if !self.element.searches_again || !self.view().is_quiet() {
            return;
        }
        self.element.searches_again = false;
        if self.text.is_small() && !self.find_bar.text.is_empty() {
            self.look_for();
            self.find_bar.wait(true, self.now);
        }
    }

    pub(super) fn look_for_news(&mut self) {
        // The line belongs to the place, which is told once the text stands still.
        if self.seen().0 == self.place() {
            self.element.line = match self.view().top_line() {
                Some(TopLine::Line(line)) => Some(line),
                _ => None,
            };
        }
        if self.view().failure() != Some(&ViewFailure::Changed) {
            self.element.size = self.text.end_of_file();
        }
        let is_counting = matches!(self.view().line_state(), LineState::Counting(_));
        self.element.counting.look(is_counting, self.now);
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
            counting: self.counting_news(),
            size: self.element.size,
            encoding: encoding_of(self.text.encoding()),
            is_binary: self.text.is_binary(),
            has_broken: self.view().has_broken(),
            is_small: self.text.is_small(),
        })
    }

    /// How far the counting of the lines is on the way to one.
    fn counting_news(&self) -> Option<ScreenTextCounting> {
        let LineState::Counting(progress) = self.view().line_state() else {
            return None;
        };
        let percent = progress.percent();
        let is_told = self.element.counting.is_long();
        is_told.then_some(ScreenTextCounting { percent })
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
