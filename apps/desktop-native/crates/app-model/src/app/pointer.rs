//! What the mouse does in a list, as in Total Commander: left moves the cursor, right marks.

use super::App;
use crate::folder::{MarkMode, RowName};
use crate::workspace::Side;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerButton {
    Primary,
    Middle,
    Secondary,
}

/// A press on a row of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowPress {
    pub side: Side,
    pub row: usize,
    pub button: PointerButton,
    pub ctrl: bool,
    pub shift: bool,
    /// 2 for the second press of a double click.
    pub clicks: usize,
    /// The right button was held: the menu instead of a mark.
    pub is_held: bool,
}

impl App {
    pub(super) fn row_pressed(&mut self, press: RowPress) {
        let RowPress { side, row, .. } = press;
        self.focus(side);
        self.path_edit = None;
        let before = self.cursor_row(side);
        if press.button != PointerButton::Middle {
            self.put_cursor(side, row);
        }
        match press.button {
            PointerButton::Middle => self.open_in_new_tab(side, row),
            PointerButton::Secondary if press.is_held || press.ctrl => self.open_file_menu(),
            PointerButton::Secondary => self.toggle_mark(side, row),
            PointerButton::Primary if press.clicks == 2 => self.open_row(side, row),
            PointerButton::Primary if press.shift => {
                let start = *self.range_start.get_or_insert(before.unwrap_or(row));
                self.mark_range(side, start, row);
                return;
            }
            PointerButton::Primary if press.ctrl => self.toggle_mark(side, row),
            PointerButton::Primary => {}
        }
        self.range_start = None;
    }

    pub(super) fn toggle_mark(&mut self, side: Side, row: usize) {
        let name = self.view(side).and_then(|view| view.rows().name_at(row));
        if let Some(RowName::Entry(name)) = name {
            self.mark(side, vec![name], MarkMode::Toggle);
        }
    }

    pub(super) fn mark_range(&mut self, side: Side, from: usize, to: usize) {
        let names = self
            .view(side)
            .map(|view| view.rows().names_between(from, to));
        self.mark(side, names.unwrap_or_default(), MarkMode::Replace);
    }
}
