//! What the user does with a text: keys, the mouse, the bars and the buttons.

/// A button of the header or of a panel.
pub use fdash_contracts::{TextPanelDto as Panel, TextToolDto as TextTool};

use crate::loaded::Target;
use crate::options::TextOption;
use crate::positions::target_of;
use crate::said::SaidKey;
use crate::selection::MOST_COPIED;
use crate::viewer::{TextAsk, TextViewer};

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
    /// The field of the panel is to take the focus, and all of its text to be selected.
    Field,
}

/// What a drawing tells of a text. Places are bytes of the file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TextAct {
    /// The first byte that is seen, and the one behind the last.
    Seen(u64, u64),
    /// A finger began to scroll, or it and its momentum ended.
    Touched(bool),
    Selected(Option<(u64, u64)>),
    /// The thumb of the bar is held at this part of its way, or let go.
    BarHeld(Option<f64>),
    Tool(TextTool),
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
            TextAct::BarHeld(position) => self.hold_bar(position),
            TextAct::Tool(tool) => self.press_tool(tool),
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
            self.wanted = None;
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
                self.line_bar.end();
                self.line_search.stop(&mut self.scans);
            }
            TextTool::Stop => self.search.stop(&mut self.scans),
            TextTool::Go => self.find_line(),
            TextTool::Close => self.close_panel(),
        }
    }

    fn toggle(&mut self, option: TextOption) {
        self.asks.push(TextAsk::Toggle(option));
    }

    /// A switched option was not saved.
    pub fn option_not_saved(&mut self) {
        self.tell(SaidKey::OptionNotSaved);
    }

    /// Something is said beside the status until something is selected.
    pub(super) fn tell(&mut self, news: SaidKey) {
        self.news = Some(news);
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

    fn open_panel(&mut self, panel: Panel) -> KeyDone {
        if self.panel != Some(panel) {
            self.close_panel();
        }
        self.panel = Some(panel);
        KeyDone::Field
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
            Some(Panel::Line) => self.end_line(),
            None => {}
        }
    }

    fn find_line(&mut self) {
        self.end_line();
        if let Some(line) = self.line_bar.line() {
            self.line_search
                .find(line, self.file.encoding, &mut self.scans);
        }
    }

    pub(super) fn end_line(&mut self) {
        self.line_bar.end();
        self.line_search.end(&mut self.scans);
    }

    /// The open panel, and the text of its field.
    pub fn field(&self) -> Option<(Panel, &str)> {
        let panel = self.panel?;
        let text = match panel {
            Panel::Find => &self.find_bar.text,
            Panel::Line => &self.line_bar.text,
        };
        Some((panel, text))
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

    /// A key while the text or its panel has the focus; `in_field` when what is typed goes to the field of the panel.
    pub fn key(&mut self, chord: &str, in_field: bool) -> KeyDone {
        match chord {
            "Escape" if self.panel.is_some() => self.close_panel(),
            "Ctrl+F" => return self.open_panel(Panel::Find),
            "Alt+C" if self.panel == Some(Panel::Find) => self.toggle_case(),
            _ if in_field => return self.field_key(chord),
            "Alt+Z" => self.toggle(TextOption::WordWrap),
            "Alt+N" => self.toggle(TextOption::LineNumbers),
            "Alt+O" => self.toggle_follow(),
            "Ctrl+G" => return self.open_panel(Panel::Line),
            "Ctrl+A" => self.act(TextAct::Selected(Some((self.file.start, self.file.end())))),
            "ArrowUp" => return self.scroll(Scroll::Rows(-1)),
            "ArrowDown" => return self.scroll(Scroll::Rows(1)),
            "PageUp" | "Shift+Space" => return self.scroll(Scroll::Pages(-1)),
            "PageDown" | "Space" => return self.scroll(Scroll::Pages(1)),
            "ArrowLeft" => return self.scroll(Scroll::Columns(-4)),
            "ArrowRight" => return self.scroll(Scroll::Columns(4)),
            "Home" | "Ctrl+Home" => self.go(self.file.start),
            "End" | "Ctrl+End" => {
                // The end the file has now, not when it was looked at last.
                self.want(Target::END);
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
        self.wanted = None;
        let is_loaded = (self.loaded.from()..self.loaded.to()).contains(&byte);
        if is_loaded && byte <= self.file.start && !self.loader.is_going() {
            self.loaded.show(target, false);
        } else if byte >= self.file.end() {
            self.want(target);
        } else {
            self.loader.go_to(target);
        }
    }

    /// Goes to a place at or behind the known end once it is known how large the file is now.
    fn want(&mut self, target: Target) {
        self.wanted = Some(target);
        self.file.bytes.refresh();
    }

    fn field_key(&mut self, chord: &str) -> KeyDone {
        match (chord, self.panel) {
            ("Enter" | "NumpadEnter", Some(Panel::Line)) => self.press_tool(TextTool::Go),
            ("Enter" | "NumpadEnter", _) => self.find(false),
            ("Shift+Enter", Some(Panel::Find)) => self.find(true),
            ("Shift+Enter", _) => {}
            _ => return KeyDone::NotMine,
        }
        KeyDone::Done
    }

    /// Asks for what is selected to be copied.
    pub fn copy(&mut self) {
        self.copying = self.copyable();
    }

    /// What is selected, when it is not too much to copy, which is said.
    pub(super) fn copyable(&mut self) -> Option<(u64, u64)> {
        let (from, to) = self.selection.range()?;
        if to - from <= MOST_COPIED {
            return Some((from, to));
        }
        self.tell(SaidKey::TooMuchToCopy);
        None
    }
}
