//! A text drawn on a grid, as the native app draws it: every character takes as many columns as Unicode says and every row is
//! as high. This side divides lines into rows, scrolls, and finds the character at a place; what the text is, is searched
//! for and is asked of the core is the shared logic (`fdash-text-model`), which only hears which bytes are seen.

mod bars;
mod pointer;
mod shown_rows;
mod wrap;

use std::collections::HashMap;

use fdash_text_model::{
    KeyDone, LoadedBlock, Scroll, Show, TextAct, TextAsk, TextOptions, TextTool, TextViewer,
};

pub use bars::{BarAct, BarView, TextAxis};
use pointer::Pointer;
pub use pointer::PointerAct;
pub use shown_rows::{PieceMark, TextBody, TextPiece, TextRowView};
use wrap::{Row, columns_of, rows_of};

/// What the user does with the text on the screen. Places are rows and columns from the first ones that are seen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GridAct {
    /// How much fits, the numbers of the lines included.
    Sized {
        rows: f64,
        columns: usize,
    },
    Scrolled {
        rows: f64,
        columns: f64,
    },
    Bar(TextAxis, BarAct),
    Pointer(PointerAct),
    Tool(TextTool),
    /// The user went into the field of the panel with the mouse.
    FieldPressed,
}

#[derive(Debug)]
pub struct GridViewer {
    pub text: TextViewer,
    /// The rows of the loaded blocks, and what they were divided for.
    rows: HashMap<u64, Vec<Row>>,
    columns: Option<usize>,
    options: TextOptions,
    /// What fits: rows, and columns with those of the numbers.
    height: f64,
    width: usize,
    /// Where the row at the top begins, and which part of it is scrolled out of sight.
    top: u64,
    hidden: f64,
    /// How many columns are scrolled out of sight.
    left: f64,
    held: Option<(TextAxis, f64)>,
    pointer: Pointer,
    /// The keys go to the field of the panel, not to the text.
    is_field_used: bool,
    now: u64,
}

impl GridViewer {
    pub fn new(place: u64, options: TextOptions, now: u64) -> Self {
        Self {
            text: TextViewer::new(place, options, now),
            rows: HashMap::new(),
            columns: None,
            options,
            height: 25.0,
            width: 80,
            top: place,
            hidden: 0.0,
            left: 0.0,
            held: None,
            pointer: Pointer::default(),
            is_field_used: false,
            now,
        }
    }

    pub fn set_options(&mut self, options: TextOptions) {
        if self.options.word_wrap != options.word_wrap {
            self.left = 0.0;
        }
        self.options = options;
        self.text.set_options(options);
    }

    pub fn act(&mut self, act: GridAct) {
        match act {
            GridAct::Sized { rows, columns } => {
                (self.height, self.width) = (rows.max(1.0), columns.max(1));
            }
            GridAct::Scrolled { rows, columns } => {
                self.scroll_by(rows);
                self.left = (self.left + columns).clamp(0.0, self.most_left());
            }
            GridAct::Bar(axis, act) => self.move_bar(axis, act),
            GridAct::Pointer(act) => self.point(act),
            GridAct::Tool(tool) => self.with_panel(|text| text.act(TextAct::Tool(tool))),
            GridAct::FieldPressed => self.is_field_used = self.text.field().is_some(),
        }
    }

    /// Whether what is typed goes to the field of the panel.
    pub fn is_field_used(&self) -> bool {
        self.is_field_used
    }

    /// The field of a panel that opens takes the keys; they go back to the text when it closes.
    fn with_panel<T>(&mut self, act: impl FnOnce(&mut TextViewer) -> T) -> T {
        let before = self.text.field().map(|(panel, _)| panel);
        let done = act(&mut self.text);
        let now = self.text.field().map(|(panel, _)| panel);
        if now != before {
            self.is_field_used = now.is_some();
        }
        done
    }

    /// `true` when the key was for the text.
    pub fn key(&mut self, chord: &str) -> bool {
        let in_field = self.is_field_used;
        match chord {
            "Ctrl+C" | "Ctrl+Insert" if !in_field => {
                self.text.copy();
                return true;
            }
            "Tab" | "Shift+Tab" if in_field => return true,
            _ => {}
        }
        match self.with_panel(|text| text.key(chord, in_field)) {
            KeyDone::NotMine => return false,
            KeyDone::Done => {}
            KeyDone::Field => self.is_field_used = true,
            KeyDone::Scroll(Scroll::Rows(by)) => self.scroll_by(f64::from(by)),
            KeyDone::Scroll(Scroll::Pages(by)) => self.scroll_by(f64::from(by) * self.page()),
            KeyDone::Scroll(Scroll::Columns(by)) => {
                self.left = (self.left + f64::from(by)).clamp(0.0, self.most_left());
            }
        }
        true
    }

    fn page(&self) -> f64 {
        (self.height - 1.0).max(1.0)
    }

    pub fn settle(&mut self, now: u64) -> Vec<TextAsk> {
        self.now = now;
        self.pull();
        self.tell_seen();
        // An answer may close the panel.
        let mut asks = self.with_panel(|text| text.settle(now));
        self.divide();
        if let Some(show) = self.text.take_show() {
            self.show(show);
        }
        // What is seen now may be marked, counted or followed.
        if self.tell_seen() {
            asks.extend(self.text.settle(now));
            self.divide();
        }
        self.left = self.left.min(self.most_left());
        asks
    }

    pub fn next_wake(&self) -> Option<u64> {
        self.text
            .next_wake()
            .into_iter()
            .chain(self.pointer.pull_due)
            .min()
    }

    /// The columns the text has beside the numbers.
    fn text_columns(&self) -> usize {
        let numbers = self.text.number_columns();
        self.width.saturating_sub(numbers).max(1)
    }

    /// Divides the loaded blocks into rows, all of them anew for another width.
    fn divide(&mut self) {
        let columns = self.options.word_wrap.then(|| self.text_columns());
        let mut old = std::mem::take(&mut self.rows);
        if self.columns != columns {
            self.columns = columns;
            old.clear();
        }
        let encoding = self.text.encoding();
        for LoadedBlock { id, block, .. } in self.text.blocks() {
            let rows = old.remove(id);
            let rows = rows.unwrap_or_else(|| rows_of(block, encoding, columns));
            self.rows.insert(*id, rows);
        }
        // Nothing is seen under the end of the text.
        if self.scrolled() + self.height > self.total() {
            self.scroll_to(f64::INFINITY);
        }
    }

    fn rows(&self, id: u64) -> &[Row] {
        self.rows.get(&id).map_or(&[], Vec::as_slice)
    }

    fn total(&self) -> f64 {
        number(self.rows.values().map(Vec::len).sum())
    }

    /// How many rows are loaded before the one with a byte; all of them for the end.
    fn rows_before(&self, byte: u64) -> f64 {
        let mut before = 0;
        for LoadedBlock { id, block, .. } in self.text.blocks() {
            let rows = self.rows(*id);
            if byte < block.to {
                let within = |row: &Row| row.place(block) <= byte;
                before += rows.partition_point(within).saturating_sub(1);
                break;
            }
            before += rows.len();
        }
        number(before)
    }

    /// The block with a loaded row, and the number of the row in it.
    fn row_at(&self, mut row: usize) -> Option<(&LoadedBlock, usize)> {
        for loaded in self.text.blocks() {
            let count = self.rows(loaded.id).len();
            if row < count {
                return Some((loaded, row));
            }
            row -= count;
        }
        None
    }

    fn row_of(&self, loaded: &LoadedBlock, row: usize) -> Option<Row> {
        self.rows(loaded.id).get(row).copied()
    }

    /// How far the view is from the first loaded row.
    fn scrolled(&self) -> f64 {
        self.rows_before(self.top) + self.hidden
    }

    fn scroll_to(&mut self, scrolled: f64) {
        let scrolled = scrolled.min(self.total() - self.height).max(0.0);
        self.top = self.byte_at(scrolled);
        self.hidden = scrolled.fract();
    }

    fn scroll_by(&mut self, by: f64) {
        if by != 0.0 {
            self.scroll_to(self.scrolled() + by);
        }
    }

    /// Where a loaded row begins; the end behind the last one.
    fn byte_at(&self, scrolled: f64) -> u64 {
        // A row that is out of sight but for a rounding error is.
        let found = self.row_at(whole(scrolled + 1e-6));
        let place =
            found.and_then(|(loaded, row)| Some(self.row_of(loaded, row)?.place(&loaded.block)));
        place.unwrap_or_else(|| self.text.blocks().last().map_or(0, |last| last.block.to))
    }

    /// Tells the shared logic which bytes are seen; `false` when it knew.
    fn tell_seen(&mut self) -> bool {
        let seen = (self.top, self.byte_at(self.scrolled() + self.height));
        let is_new = self.text.seen() != seen;
        self.text.act(TextAct::Seen(seen.0, seen.1));
        is_new && self.text.seen() == seen
    }

    fn show(
        &mut self,
        Show {
            target,
            is_seen_enough,
        }: Show,
    ) {
        let row = self.rows_before(target.byte);
        let below = row - self.scrolled();
        // The last row may be cut by the edge.
        if !is_seen_enough || below < 0.0 || below > self.height * 0.9 {
            self.scroll_to(row - target.fraction * self.height);
            // Kept to the byte when it is at the top.
            let is_loaded = target.byte < self.text.blocks().last().map_or(0, |last| last.block.to);
            if is_loaded && self.rows_before(self.top) == row {
                self.top = target.byte;
            }
        }
        self.show_across(target.byte, target.until, target.fraction);
    }

    /// Scrolls across when these bytes are out of sight there.
    fn show_across(&mut self, byte: u64, until: u64, fraction: f64) {
        let found = self.row_at(whole(self.rows_before(byte)));
        let Some((loaded, row)) = found.filter(|_| until > byte) else {
            return;
        };
        let Some(begins) = self.row_of(loaded, row).map(|row| row.place(&loaded.block)) else {
            return;
        };
        let columns = |to| {
            let before = loaded.block.slice(begins, to);
            number(columns_of(before, self.text.encoding()))
        };
        let (from, to) = (columns(byte), columns(until));
        let width = number(self.text_columns());
        if from < self.left || to > self.left + width {
            let left = from - (width * fraction).min((width - (to - from)).max(0.0));
            self.left = left.clamp(0.0, self.most_left());
        }
    }
}

/// So many rows or columns that a number of them is exact.
#[expect(
    clippy::cast_precision_loss,
    reason = "far fewer are loaded than a number has places for"
)]
const fn number(count: usize) -> f64 {
    count as f64
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a number of rows or columns; what is below zero is none"
)]
const fn whole(number: f64) -> usize {
    number as usize
}
