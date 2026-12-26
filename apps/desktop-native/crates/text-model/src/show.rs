//! What is drawn of a text: its header, the open panel, the rows that are seen as pieces of one look, and the bars.

use crate::positions::{position_of, target_of};
use crate::viewer::{Failure, Panel, TextViewer};
use crate::viewer_acts::{TextAxis, TextTool};
use crate::window::rows;
use crate::sizes::Sizes;

/// A button of the header or of a panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolView {
    pub tool: TextTool,
    pub text: &'static str,
    /// The accessible name, with its key the tooltip.
    pub label: &'static str,
    pub key: Option<&'static str>,
    /// Switched on, or its panel is open.
    pub is_on: bool,
}

/// Said beside the status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteView {
    pub text: String,
    pub is_failure: bool,
}

/// The open panel; its field is the app's field in use while the keys go there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolPanelView {
    pub label: &'static str,
    pub text: String,
    pub tools: Vec<ToolView>,
    pub outcome: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PieceMark {
    Selected,
    /// The match gone to.
    Current,
    Found,
}

/// Characters beside each other that look the same; each takes as many columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextPiece {
    /// From the first column that is seen.
    pub column: usize,
    pub text: String,
    /// 2 for characters that take two columns.
    pub columns_each: usize,
    /// All of them together.
    pub columns: usize,
    pub mark: Option<PieceMark>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextRowView {
    pub number: Option<String>,
    pub pieces: Vec<TextPiece>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarView {
    /// How far through the text it is, from 0 to 1.
    pub position: f64,
    /// Which part of the text is seen; a file that is not loaded whole does not tell.
    pub share: Option<f64>,
    /// What the position is called while the thumb is held.
    pub label: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextBody {
    /// How much fits, as it was told last: rows and columns.
    pub size: (f64, usize),
    pub status: String,
    /// Where the reader is.
    pub place: String,
    pub note: Option<NoteView>,
    pub tools: Vec<ToolView>,
    pub panel: Option<ToolPanelView>,
    /// The columns of the numbers; 0 without them.
    pub number_columns: usize,
    /// Which part of the first row is scrolled out of sight.
    pub hidden: f64,
    /// Which part of the first column is.
    pub hidden_across: f64,
    pub rows: Vec<TextRowView>,
    pub down: Option<BarView>,
    pub across: Option<BarView>,
}

impl TextViewer {
    pub fn body(&self, sizes: Sizes) -> TextBody {
        TextBody {
            rows: self.shown_rows(),
            ..self.frame(sizes)
        }
    }

    /// All but the rows, for a drawing that holds the loaded text itself.
    pub fn frame(&self, sizes: Sizes) -> TextBody {
        TextBody {
            size: (self.height, self.width),
            status: self.status(sizes),
            place: self.place_text(sizes),
            note: self.note(),
            tools: self.tools(),
            panel: self.panel_view(),
            number_columns: self.numbers.columns(),
            hidden: self.window.hidden(),
            hidden_across: self.left.fract(),
            rows: Vec::new(),
            down: self.down_bar(sizes),
            across: self.across_bar(),
        }
    }

    fn status(&self, sizes: Sizes) -> String {
        if self.is_shown {
            let size = sizes.size(self.file.end());
            format!("{size} · {}", self.file.encoding.name())
        } else if self.failure.is_some() {
            "Not read".to_owned()
        } else {
            "Reading the text…".to_owned()
        }
    }

    /// Exactly 0 at the beginning and 1 at the end.
    fn position(&self) -> f64 {
        let bottom = self.window.byte_at(self.window.height);
        position_of(self.window.top(), bottom, self.file.start, self.file.end())
    }

    fn name_of(&self, position: f64, sizes: Sizes) -> String {
        let (byte, _) = target_of(position, self.file.start, self.file.end());
        format!("{} %, {}", (position * 100.0).round(), sizes.size(byte))
    }

    fn place_text(&self, sizes: Sizes) -> String {
        if !self.is_shown {
            return String::new();
        }
        let place = (!self.file.is_small()).then(|| self.name_of(self.position(), sizes));
        let parts = place.into_iter().chain(self.numbers.detail(&self.window));
        parts.collect::<Vec<_>>().join(" · ")
    }

    fn note(&self) -> Option<NoteView> {
        let failure = self.failure.as_ref().map(|failure| match failure {
            Failure::Changed => "The file has changed.".to_owned(),
            Failure::NotRead(why) => format!("The file could not be read: {why}"),
        });
        let is_failure = failure.is_some();
        let news = || {
            let follow = self.follow.news().map(str::to_owned);
            follow.or_else(|| self.news.clone())
        };
        let text = failure.or_else(news).or_else(|| self.remark())?;
        Some(NoteView { text, is_failure })
    }

    /// What is to be known of the way the text is shown.
    fn remark(&self) -> Option<String> {
        if !self.is_shown {
            return None;
        }
        if self.file.is_binary {
            let text =
                "This looks like a binary file: shown as text, control characters as symbols.";
            return Some(text.to_owned());
        }
        if self.file.encoding == crate::TextEncoding::Windows1252 {
            return Some("This file is not valid UTF-8: shown as Windows-1252.".to_owned());
        }
        let broken = "Some bytes are no valid text: shown as \u{fffd}.";
        self.window.has_broken().then(|| broken.to_owned())
    }

    fn tools(&self) -> Vec<ToolView> {
        let tool = |tool, text, label, key, is_on| ToolView {
            tool,
            text,
            label,
            key: Some(key),
            is_on,
        };
        let (find, line) = (Some(Panel::Find), Some(Panel::Line));
        let follow = "Stay at the end while the file grows";
        vec![
            tool(TextTool::Find, "Find", "Find", "Ctrl+F", self.panel == find),
            tool(
                TextTool::Line,
                "Line…",
                "Go to line",
                "Ctrl+G",
                self.panel == line,
            ),
            tool(
                TextTool::Numbers,
                "Numbers",
                "Line numbers",
                "Alt+N",
                self.options.line_numbers,
            ),
            tool(
                TextTool::Wrap,
                "Wrap",
                "Word wrap",
                "Alt+Z",
                self.options.word_wrap,
            ),
            tool(
                TextTool::Follow,
                "Follow",
                follow,
                "Alt+O",
                self.follow.is_on(),
            ),
        ]
    }

    fn panel_view(&self) -> Option<ToolPanelView> {
        let (label, text) = self.field()?;
        let tool = |tool, text, label, key| ToolView {
            tool,
            text,
            label,
            key,
            is_on: tool == TextTool::MatchCase && self.find_bar.match_case,
        };
        let stop = tool(TextTool::Stop, "Stop", "Stop", None);
        let (mut tools, outcome, can_stop) = if self.panel == Some(Panel::Find) {
            let tools = vec![
                tool(TextTool::Previous, "↑", "Previous", Some("Shift+Enter")),
                tool(TextTool::Next, "↓", "Next", Some("Enter")),
                tool(TextTool::MatchCase, "Aa", "Match case", Some("Alt+C")),
            ];
            let outcome = self.find_bar.outcome(&self.search);
            (tools, outcome, self.find_bar.is_long())
        } else {
            let tools = vec![tool(TextTool::Go, "Go", "Go", Some("Enter"))];
            let outcome = self.line_bar.outcome().to_owned();
            (tools, outcome, self.line_bar.is_busy())
        };
        tools.extend(can_stop.then_some(stop));
        tools.push(tool(TextTool::Close, "✕", "Close", Some("Escape")));
        Some(ToolPanelView {
            label,
            text: text.to_owned(),
            tools,
            outcome,
        })
    }

    fn down_bar(&self, sizes: Sizes) -> Option<BarView> {
        let held = self.held_at(TextAxis::Down);
        if self.file.is_small() {
            let (count, height) = (rows(self.window.row_count()), self.window.height);
            let most = count - height;
            return (most > 0.0).then(|| BarView {
                position: held.unwrap_or(self.window.scrolled() / most),
                share: Some(height / count),
                label: None,
            });
        }
        self.is_shown.then(|| BarView {
            position: held.unwrap_or_else(|| self.position()),
            share: None,
            label: held.map(|position| self.name_of(position, sizes)),
        })
    }

    fn across_bar(&self) -> Option<BarView> {
        let most = self.most_left();
        (most > 0.0).then(|| BarView {
            position: self.held_at(TextAxis::Across).unwrap_or(self.left / most),
            share: Some(1.0 - most / rows(self.window.widest())),
            label: None,
        })
    }

    fn held_at(&self, axis: TextAxis) -> Option<f64> {
        let held = self.held.filter(|(held, _)| *held == axis);
        held.map(|(_, position)| position)
    }
}
