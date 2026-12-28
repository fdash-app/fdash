//! What the user does with a text: keys, the mouse and the bar of a large file.

use super::TextViewer;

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
        }
    }

    /// Reads again what could not be read.
    pub fn retry(&mut self) {
        self.at().retry();
        self.follow.hurry(self.now);
    }

    fn scroll(&mut self, by: Scroll) -> KeyDone {
        self.at().scroll();
        KeyDone::Scroll(by)
    }

    /// A key of a text: it scrolls, goes to an end or selects everything.
    pub fn key(&mut self, chord: &str) -> KeyDone {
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
}
