//! What is drawn around the lines of a text: its header, the open panel and the bar of a large file.

use fdash_contracts::{
    TextBarViewDto, TextFrameDto, TextNoteViewDto, TextPanelViewDto, TextToolViewDto,
};

use super::TextViewer;
use super::acts::{Panel, TextTool};
use super::said::{Said, SaidKey, count, failed, said, said_with, scanning, size, text};
use crate::reader::{TextEncoding, WhyNotRead};
use crate::view::{LineState, MOST_COPIED, TopLine, ViewFailure, target_of};

fn remarked(key: SaidKey) -> Said {
    match key {
        SaidKey::TooMuchToCopy => said_with(key, [("most", size(MOST_COPIED))]),
        key => said(key),
    }
}

fn numbered(line: TopLine) -> Said {
    match line {
        TopLine::Line(line) => said_with(SaidKey::Line, [("line", count(line))]),
        TopLine::Counting(progress) => {
            scanning(progress, SaidKey::CountingLines, SaidKey::CountingLinesAt)
        }
        TopLine::NotCounted => said(SaidKey::LinesNotCounted),
    }
}

fn tool(tool: TextTool, key: Option<&str>, is_on: bool) -> TextToolViewDto {
    let key = key.map(Into::into);
    TextToolViewDto { tool, key, is_on }
}

impl TextViewer {
    pub fn frame(&self) -> TextFrameDto {
        TextFrameDto {
            status: self.status(),
            place: self.place_said(),
            note: self.note(),
            tools: self.tools(),
            panel: self.panel_view(),
            number_columns: self.number_columns() as u64,
            bar: self.bar(),
        }
    }

    fn status(&self) -> Said {
        if self.view().is_shown() {
            let encoding = text(self.text.encoding().name());
            let values = [
                ("size", size(self.text.end_of_file())),
                ("encoding", encoding),
            ];
            said_with(SaidKey::Status, values)
        } else if self.view().failure().is_some() {
            said(SaidKey::NotRead)
        } else {
            said(SaidKey::Reading)
        }
    }

    fn name_of(&self, position: f64) -> Said {
        let (byte, _) = target_of(position, self.text.start(), self.text.end_of_file());
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a position is from 0 to 1"
        )]
        let percent = (position * 100.0).round() as u64;
        let values = [("percent", count(percent)), ("size", size(byte))];
        said_with(SaidKey::Position, values)
    }

    fn place_said(&self) -> Vec<Said> {
        if !self.view().is_shown() {
            return Vec::new();
        }
        let place = (!self.text.is_small()).then(|| self.name_of(self.text.position(&self.key)));
        let parts = place
            .into_iter()
            .chain(self.view().top_line().map(numbered));
        parts.collect()
    }

    fn note(&self) -> Option<TextNoteViewDto> {
        let failure = self.view().failure().map(|failure| match failure {
            ViewFailure::Changed => said(SaidKey::Changed),
            ViewFailure::NotRead(WhyNotRead::Failed(why)) => failed(SaidKey::ReadFailed, why),
            ViewFailure::NotRead(WhyNotRead::TooShort) => said(SaidKey::ReadTooShort),
            ViewFailure::NotRead(WhyNotRead::ChangesTooFast) => said(SaidKey::ChangesTooFast),
        });
        let is_failure = failure.is_some();
        let other = || self.follow.news().or(self.news).or_else(|| self.remark());
        let said = failure.or_else(|| other().map(remarked))?;
        Some(TextNoteViewDto { said, is_failure })
    }

    /// What is to be known of the way the text is shown.
    fn remark(&self) -> Option<SaidKey> {
        if !self.view().is_shown() {
            None
        } else if self.text.is_binary() {
            Some(SaidKey::Binary)
        } else if self.text.encoding() == TextEncoding::Windows1252 {
            Some(SaidKey::Windows1252)
        } else {
            self.view().has_broken().then_some(SaidKey::Broken)
        }
    }

    fn tools(&self) -> Vec<TextToolViewDto> {
        let is_open = |panel| self.panel == Some(panel);
        vec![
            tool(TextTool::Find, Some("Ctrl+F"), is_open(Panel::Find)),
            tool(TextTool::Line, Some("Ctrl+G"), is_open(Panel::Line)),
            tool(TextTool::Numbers, Some("Alt+N"), self.options.line_numbers),
            tool(TextTool::Wrap, Some("Alt+Z"), self.options.word_wrap),
            tool(TextTool::Follow, Some("Alt+O"), self.follow.is_on()),
        ]
    }

    fn panel_view(&self) -> Option<TextPanelViewDto> {
        let (panel, text) = self.field()?;
        let (mut tools, outcome, can_stop) = match panel {
            Panel::Find => {
                let match_case = self.find_bar.match_case;
                let tools = vec![
                    tool(TextTool::Previous, Some("Shift+Enter"), false),
                    tool(TextTool::Next, Some("Enter"), false),
                    tool(TextTool::MatchCase, Some("Alt+C"), match_case),
                ];
                let outcome = self.find_bar.outcome(self.view().search_state());
                (tools, outcome, self.find_bar.is_long())
            }
            Panel::Line => {
                let tools = vec![tool(TextTool::Go, Some("Enter"), false)];
                let state = self.view().line_state();
                let is_busy = matches!(state, LineState::Counting(_));
                (tools, self.line_bar.outcome(state), is_busy)
            }
        };
        tools.extend(can_stop.then(|| tool(TextTool::Stop, None, false)));
        tools.push(tool(TextTool::Close, Some("Escape"), false));
        Some(TextPanelViewDto {
            panel,
            text: text.into(),
            tools,
            outcome,
        })
    }

    fn bar(&self) -> Option<TextBarViewDto> {
        let is_large = self.view().is_shown() && !self.text.is_small();
        let held = self.view().held();
        is_large.then(|| TextBarViewDto {
            position: held.unwrap_or_else(|| self.text.position(&self.key)),
            label: held.map(|position| self.name_of(position)),
        })
    }
}
