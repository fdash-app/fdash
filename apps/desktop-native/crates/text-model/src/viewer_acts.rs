//! What the user does with a text: keys, the mouse, the bars and the buttons.

use crate::loader::Target;
use crate::options::TextOption;
use crate::positions::target_of;
use crate::selection::MOST_COPIED;
use crate::viewer::{Panel, TextAsk, TextViewer};
use crate::window::rows;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAxis {
    Down,
    Across,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BarAct {
    /// The thumb was dragged to this part of its way.
    Drag(f64),
    /// The thumb was let go.
    Drop,
    /// The bar was pressed beside the thumb.
    Page { forward: bool },
}

/// A button of the header or of a panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextTool {
    Find,
    Line,
    Numbers,
    Wrap,
    Follow,
    Retry,
    Previous,
    Next,
    MatchCase,
    Stop,
    Go,
    Close,
}

/// What a drawing tells of a text. Places are counted in rows and columns from the first ones that are seen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TextAct {
    /// How much fits, the numbers of the lines included.
    Sized {
        rows: f64,
        columns: usize,
    },
    Scrolled {
        rows: f64,
        columns: f64,
    },
    /// The drawing scrolls itself: so many rows from the first loaded one, and columns, are over and beside the view.
    ScrolledTo {
        rows: f64,
        columns: f64,
    },
    /// The loaded lines are so many columns wide, where the drawing knows better than the count.
    Wide(usize),
    /// A finger began to scroll, or it and its momentum ended.
    Touched(bool),
    /// The user selected these bytes in the drawing.
    Selected(Option<(u64, u64)>),
    Bar(TextAxis, BarAct),
    Pressed {
        row: f64,
        column: f64,
        clicks: usize,
    },
    Dragged {
        row: f64,
        column: f64,
    },
    Released,
    Tool(TextTool),
    /// The user went into the field of the panel with the mouse.
    FieldPressed,
    /// The focus went to the text.
    TextFocused,
}

impl TextViewer {
    pub fn act(&mut self, act: TextAct) {
        match act {
            TextAct::Sized { rows, columns } => {
                (self.height, self.width) = (rows.max(1.0), columns.max(1));
            }
            TextAct::Scrolled { rows, columns } => {
                self.scroll(rows);
                self.left = (self.left + columns).clamp(0.0, self.most_left());
            }
            TextAct::ScrolledTo { rows, columns } => {
                if self.is_shown && !self.loader.is_going() {
                    self.loader.stay();
                    self.window.scroll_to(rows);
                    self.left = columns.max(0.0);
                }
            }
            TextAct::Wide(columns) => self.window.widest = self.window.widest.max(columns),
            TextAct::Touched(is_touched) => self.window.is_touched = is_touched,
            TextAct::Selected(range) => {
                self.news = None;
                match range {
                    Some((from, to)) => self.selection.set(from, to),
                    None => self.selection.clear(),
                }
                self.window.held = self.selection.range();
            }
            TextAct::Bar(axis, act) => self.move_bar(axis, act),
            TextAct::Pressed {
                row,
                column,
                clicks,
            } => {
                self.is_field_used = false;
                self.news = None;
                let column = self.text_column(column);
                self.selection.press(&self.window, row, column, clicks);
            }
            TextAct::Dragged { row, column } => {
                let column = self.text_column(column);
                self.selection.drag(&self.window, row, column);
            }
            TextAct::Released => self.selection.dragged = None,
            TextAct::Tool(tool) => self.press_tool(tool),
            TextAct::FieldPressed => self.is_field_used = self.panel.is_some(),
            TextAct::TextFocused => self.is_field_used = false,
        }
    }

    /// A column of the view as one of the row.
    fn text_column(&self, column: f64) -> f64 {
        column - rows(self.numbers.columns()) + self.left
    }

    fn scroll(&mut self, by: f64) {
        if by == 0.0 {
            return;
        }
        self.loader.stay();
        if self.is_shown {
            self.window.scroll_by(by);
        } else {
            // Who scrolls before the text is there wants its beginning.
            self.loader.go_to(Target::top(0));
        }
    }

    fn page(&self) -> f64 {
        (self.height - 1.0).max(1.0)
    }

    fn move_bar(&mut self, axis: TextAxis, act: BarAct) {
        match act {
            BarAct::Drop => self.held = None,
            BarAct::Page { forward } => {
                let way = if forward { 1.0 } else { -1.0 };
                if axis == TextAxis::Down {
                    self.scroll(way * self.page());
                } else {
                    let left = self.left + way * rows(self.text_columns());
                    self.left = left.clamp(0.0, self.most_left());
                }
            }
            BarAct::Drag(position) => {
                let position = position.clamp(0.0, 1.0);
                self.held = Some((axis, position));
                self.loader.stay();
                if axis == TextAxis::Across {
                    self.left = position * self.most_left();
                } else if self.file.is_small() {
                    let most = rows(self.window.row_count()) - self.height;
                    self.window.scroll_to(position * most.max(0.0));
                } else {
                    let (byte, fraction) = target_of(position, self.file.start, self.file.end());
                    self.loader.drag_to(Target { byte, fraction });
                }
            }
        }
    }

    fn press_tool(&mut self, tool: TextTool) {
        match tool {
            TextTool::Find => self.switch_panel(Panel::Find),
            TextTool::Line => self.switch_panel(Panel::Line),
            TextTool::Numbers => self.toggle(TextOption::LineNumbers),
            TextTool::Wrap => self.toggle(TextOption::WordWrap),
            TextTool::Follow => self.toggle_follow(),
            TextTool::Retry => self.retry(),
            TextTool::Previous => self.find(true),
            TextTool::Next => self.find(false),
            TextTool::MatchCase => self.toggle_case(),
            TextTool::Stop if self.panel == Some(Panel::Line) => {
                self.line_bar.stop(&mut self.scans);
            }
            TextTool::Stop => self.search.stop(&mut self.scans),
            TextTool::Go => self.line_bar.go(self.file.encoding, &mut self.scans),
            TextTool::Close => self.close_panel(),
        }
    }

    fn toggle(&mut self, option: TextOption) {
        self.asks.push(TextAsk::Toggle(option));
    }

    /// Something is said beside the status until the text is pressed.
    pub fn tell(&mut self, news: &str) {
        self.news = Some(news.to_owned());
    }

    fn toggle_follow(&mut self) {
        if self.follow.is_on() {
            self.follow.stop();
            self.is_stalled = false;
        } else {
            self.follow.start(self.now);
            self.loader.go_to_end(&self.file, &self.window);
        }
    }

    fn toggle_case(&mut self) {
        self.find_bar.match_case = !self.find_bar.match_case;
        let is_searched = !self.search.query().text.is_empty() || self.file.is_small();
        self.find_bar.take(&mut self.search, &mut self.scans);
        if is_searched {
            self.find(false);
        }
    }

    fn switch_panel(&mut self, panel: Panel) {
        let was_open = self.panel == Some(panel);
        self.close_panel();
        if !was_open {
            self.open_panel(panel);
        }
    }

    fn open_panel(&mut self, panel: Panel) {
        if self.panel != Some(panel) {
            self.close_panel();
        }
        self.panel = Some(panel);
        self.is_field_used = true;
    }

    pub(super) fn close_panel(&mut self) {
        match self.panel.take() {
            Some(Panel::Find) => {
                self.find_bar.end();
                // Selected, so it can be copied and is still seen.
                if let Some(found) = self.search.current() {
                    self.selection.set(found.byte, found.byte + found.bytes);
                }
                self.search.clear(&mut self.scans);
            }
            Some(Panel::Line) => self.line_bar.end(&mut self.scans),
            None => {}
        }
        self.is_field_used = false;
    }

    /// The text of the field in the open panel.
    pub fn field(&self) -> Option<(&'static str, &str)> {
        Some(match self.panel? {
            Panel::Find => ("Find", self.find_bar.text.as_str()),
            Panel::Line => ("Go to line", self.line_bar.text.as_str()),
        })
    }

    pub fn is_field_used(&self) -> bool {
        self.is_field_used
    }

    pub fn edited(&mut self, text: String) {
        match self.panel {
            Some(Panel::Find) => {
                let is_small = self.file.is_small();
                let (search, scans) = (&mut self.search, &mut self.scans);
                self.find_bar
                    .edited(&text, is_small, self.now, search, scans);
            }
            Some(Panel::Line) => self.line_bar.text = text,
            None => {}
        }
    }

    /// A key while the text or its panel has the focus; `true` when it was for them.
    pub fn key(&mut self, chord: &str) -> bool {
        match chord {
            "Escape" if self.panel.is_some() => self.close_panel(),
            "Ctrl+F" => self.open_panel(Panel::Find),
            "Alt+C" if self.panel == Some(Panel::Find) => self.toggle_case(),
            _ if self.is_field_used => return self.field_key(chord),
            "Alt+Z" => self.toggle(TextOption::WordWrap),
            "Alt+N" => self.toggle(TextOption::LineNumbers),
            "Alt+O" => self.toggle_follow(),
            "Ctrl+G" => self.open_panel(Panel::Line),
            "Ctrl+A" => self.selection.set(self.file.start, self.file.end()),
            "Ctrl+C" | "Ctrl+Insert" => self.copy(),
            "ArrowUp" => self.scroll(-1.0),
            "ArrowDown" => self.scroll(1.0),
            "PageUp" | "Shift+Space" => self.scroll(-self.page()),
            "PageDown" | "Space" => self.scroll(self.page()),
            "ArrowLeft" => self.left = (self.left - 4.0).max(0.0),
            "ArrowRight" => self.left = (self.left + 4.0).min(self.most_left()),
            "Home" | "Ctrl+Home" => {
                self.left = 0.0;
                self.loader.stay();
                if self.window.from() <= self.file.start && !self.loader.is_going() {
                    self.window.scroll_to(0.0);
                } else {
                    self.loader.go_to(Target::top(0));
                }
            }
            "End" | "Ctrl+End" => {
                // The end the file has now, not when it was looked at last.
                self.is_end_wanted = true;
                self.file.bytes.refresh();
            }
            _ => return false,
        }
        true
    }

    fn field_key(&mut self, chord: &str) -> bool {
        match (chord, self.panel) {
            ("Enter" | "NumpadEnter", Some(Panel::Line)) => self.press_tool(TextTool::Go),
            ("Enter" | "NumpadEnter", _) => self.find(false),
            ("Shift+Enter", Some(Panel::Find)) => self.find(true),
            ("Tab" | "Shift+Tab" | "Shift+Enter", _) => {}
            _ => return false,
        }
        true
    }

    fn copy(&mut self) {
        let Some((from, to)) = self.selection.range() else {
            return;
        };
        if to - from > MOST_COPIED {
            self.tell("This is too much to copy at once: up to 2 MiB can be copied.");
        } else {
            self.copying = Some((from, to));
        }
    }
}
