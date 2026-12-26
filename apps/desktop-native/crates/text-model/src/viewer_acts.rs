//! What the user does with a text: keys, the mouse, the bars and the buttons.

use crate::loaded::Target;
use crate::options::TextOption;
use crate::positions::target_of;
use crate::selection::MOST_COPIED;
use crate::viewer::{Panel, TextAsk, TextViewer};

/// How far a key scrolls. The drawing does it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scroll {
    Rows(i8),
    /// A little less than what is seen.
    Pages(i8),
    Columns(i8),
}

/// What became of a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyDone {
    NotMine,
    Done,
    Scroll(Scroll),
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

/// What a drawing tells of a text. Places are bytes of the file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TextAct {
    /// The first byte that is seen, and the one behind the last.
    Seen(u64, u64),
    /// A finger began to scroll, or it and its momentum ended.
    Touched(bool),
    Selected(Option<(u64, u64)>),
    /// The text was pressed with the mouse.
    Pressed,
    /// The thumb of the bar is held at this part of its way, or let go.
    BarHeld(Option<f64>),
    Tool(TextTool),
    /// The user went into the field of the panel with the mouse.
    FieldPressed,
    /// The focus went to the text.
    TextFocused,
}

impl TextViewer {
    pub fn act(&mut self, act: TextAct) {
        match act {
            TextAct::Seen(top, bottom) => {
                if self.is_shown && !self.loader.is_going() {
                    self.loaded.seen = (top, bottom.max(top));
                }
            }
            TextAct::Touched(is_touched) => self.loaded.is_touched = is_touched,
            TextAct::Selected(range) => {
                self.news = None;
                match range {
                    Some((from, to)) => self.selection.set(from, to),
                    None => self.selection.clear(),
                }
                self.loaded.held = self.selection.range();
            }
            TextAct::Pressed => {
                self.is_field_used = false;
                self.news = None;
            }
            TextAct::BarHeld(position) => self.hold_bar(position),
            TextAct::Tool(tool) => self.press_tool(tool),
            TextAct::FieldPressed => self.is_field_used = self.panel.is_some(),
            TextAct::TextFocused => self.is_field_used = false,
        }
    }

    fn scroll(&mut self, by: Scroll) -> KeyDone {
        self.loader.stay();
        if !self.is_shown {
            // Who scrolls before the text is there wants its beginning.
            self.loader.go_to(Target::top(0));
        }
        KeyDone::Scroll(by)
    }

    fn hold_bar(&mut self, position: Option<f64>) {
        self.held = position.map(|position| position.clamp(0.0, 1.0));
        if let Some(position) = self.held {
            let (byte, fraction) = target_of(position, self.file.start, self.file.end());
            self.loader.drag_to(Target {
                byte,
                until: byte,
                fraction,
            });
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
            self.loader.go_to_end(&self.file, &self.loaded);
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

    /// A key while the text or its panel has the focus.
    pub fn key(&mut self, chord: &str) -> KeyDone {
        match chord {
            "Escape" if self.panel.is_some() => self.close_panel(),
            "Ctrl+F" => self.open_panel(Panel::Find),
            "Alt+C" if self.panel == Some(Panel::Find) => self.toggle_case(),
            _ if self.is_field_used => return self.field_key(chord),
            "Alt+Z" => self.toggle(TextOption::WordWrap),
            "Alt+N" => self.toggle(TextOption::LineNumbers),
            "Alt+O" => self.toggle_follow(),
            "Ctrl+G" => self.open_panel(Panel::Line),
            "Ctrl+A" => self.act(TextAct::Selected(Some((self.file.start, self.file.end())))),
            "Ctrl+C" | "Ctrl+Insert" => self.copy(),
            "ArrowUp" => return self.scroll(Scroll::Rows(-1)),
            "ArrowDown" => return self.scroll(Scroll::Rows(1)),
            "PageUp" | "Shift+Space" => return self.scroll(Scroll::Pages(-1)),
            "PageDown" | "Space" => return self.scroll(Scroll::Pages(1)),
            "ArrowLeft" => return self.scroll(Scroll::Columns(-4)),
            "ArrowRight" => return self.scroll(Scroll::Columns(4)),
            "Home" | "Ctrl+Home" => self.go(self.file.start),
            "End" | "Ctrl+End" => {
                // The end the file has now, not when it was looked at last.
                self.is_end_wanted = true;
                self.file.bytes.refresh();
            }
            _ => return KeyDone::NotMine,
        }
        KeyDone::Done
    }

    /// Goes to the beginning of a line.
    pub(super) fn go(&mut self, byte: u64) {
        let target = Target {
            until: byte + 1,
            ..Target::top(byte)
        };
        self.loader.stay();
        let is_loaded = (self.loaded.from()..self.loaded.to()).contains(&byte);
        if is_loaded && byte <= self.file.start && !self.loader.is_going() {
            self.loaded.show(target, false);
        } else {
            self.loader.go_to(target);
        }
    }

    fn field_key(&mut self, chord: &str) -> KeyDone {
        match (chord, self.panel) {
            ("Enter" | "NumpadEnter", Some(Panel::Line)) => self.press_tool(TextTool::Go),
            ("Enter" | "NumpadEnter", _) => self.find(false),
            ("Shift+Enter", Some(Panel::Find)) => self.find(true),
            ("Tab" | "Shift+Tab" | "Shift+Enter", _) => {}
            _ => return KeyDone::NotMine,
        }
        KeyDone::Done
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
