//! What the user does with a text: keys, the mouse, the bars and the buttons.

/// A button of the header or of a panel.
pub use fdash_contracts::{TextPanelDto as Panel, TextToolDto as TextTool};

use super::options::TextOption;
use super::said::SaidKey;
use super::{TextAsk, TextViewer};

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
            TextAct::Seen(top, bottom) => self.at().see(top, bottom),
            TextAct::Touched(is_touched) => self.at().touch(is_touched),
            TextAct::Selected(range) => {
                self.news = None;
                self.at().select(range);
            }
            TextAct::BarHeld(position) => self.at().hold_bar(position),
            TextAct::Tool(tool) => self.press_tool(tool),
        }
    }

    fn scroll(&mut self, by: Scroll) -> KeyDone {
        self.at().scroll();
        KeyDone::Scroll(by)
    }

    fn press_tool(&mut self, tool: TextTool) {
        match tool {
            TextTool::Find => self.switch_panel(Panel::Find),
            TextTool::Line => self.switch_panel(Panel::Line),
            TextTool::Numbers => self.toggle(TextOption::LineNumbers),
            TextTool::Wrap => self.toggle(TextOption::WordWrap),
            TextTool::Follow => self.toggle_follow(),
            TextTool::Retry => {
                self.at().retry();
                self.follow_again();
            }
            TextTool::Previous => self.find(true),
            TextTool::Next => self.find(false),
            TextTool::MatchCase => self.toggle_case(),
            TextTool::Stop if self.panel == Some(Panel::Line) => {
                self.line_bar.end();
                self.at().stop_line();
            }
            TextTool::Stop => self.at().stop_search(),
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

    fn toggle_follow(&mut self) {
        if self.follow.is_on() {
            self.follow.stop();
            self.at().pause(false);
        } else {
            self.at().leave_line();
            self.follow.start(self.now);
            self.at().show_end();
        }
    }

    /// Looks for what is typed: what was found of another text is forgotten.
    pub(super) fn look_for(&mut self) {
        let query = self.find_bar.take_query();
        self.at().look_for(query);
    }

    pub(super) fn find(&mut self, back: bool) {
        self.look_for();
        self.at().find(back);
    }

    fn toggle_case(&mut self) {
        self.find_bar.match_case = !self.find_bar.match_case;
        let is_searched = !self.view().query().text.is_empty() || self.text.is_small();
        self.look_for();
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
                self.at().select_found();
                self.at().end_search();
            }
            Some(Panel::Line) => self.end_line(),
            None => {}
        }
    }

    fn find_line(&mut self) {
        self.end_line();
        if let Some(line) = self.line_bar.line() {
            self.at().go_to_line(line);
        }
    }

    pub(super) fn end_line(&mut self) {
        self.line_bar.end();
        self.at().forget_line();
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
                self.find_bar.edited(&text);
                self.look_for();
                self.find_bar.wait(self.text.is_small(), self.now);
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
            _ => return self.move_key(chord),
        }
        KeyDone::Done
    }

    /// A key of a text without panels: it scrolls, goes to an end or selects everything.
    pub fn move_key(&mut self, chord: &str) -> KeyDone {
        match chord {
            "Ctrl+A" => self.act(TextAct::Selected(Some((
                self.text.start(),
                self.text.end_of_file(),
            )))),
            "ArrowUp" => return self.scroll(Scroll::Rows(-1)),
            "ArrowDown" => return self.scroll(Scroll::Rows(1)),
            "PageUp" | "Shift+Space" => return self.scroll(Scroll::Pages(-1)),
            "PageDown" | "Space" => return self.scroll(Scroll::Pages(1)),
            "ArrowLeft" => return self.scroll(Scroll::Columns(-4)),
            "ArrowRight" => return self.scroll(Scroll::Columns(4)),
            "Home" | "Ctrl+Home" => {
                let start = self.text.start();
                self.at().go_to(start);
            }
            "End" | "Ctrl+End" => self.at().go_to_end(),
            _ => return KeyDone::NotMine,
        }
        KeyDone::Done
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
}
