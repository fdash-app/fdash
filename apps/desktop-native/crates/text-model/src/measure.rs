//! How wide text is and where it is broken into rows. A drawing on a grid counts columns; a browser has fonts of its own
//! and says itself what the count cannot tell.

use std::fmt;

use unicode_width::UnicodeWidthChar as _;

pub trait Measure: fmt::Debug {
    /// How many columns a character takes beside any other one. `None` when that cannot be said: its font has another
    /// width, or it joins with its neighbours.
    fn columns(&self, character: char) -> Option<usize>;

    /// Where the rows of some lines begin, for lines with a character that has no number of columns: for each line the
    /// places behind its first row, counted in characters. `lines` are joined by line feeds.
    fn breaks(&self, lines: &str, columns: usize) -> Vec<Vec<usize>>;
}

/// A grid: every character has the columns Unicode gives it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Grid;

impl Measure for Grid {
    fn columns(&self, character: char) -> Option<usize> {
        Some(character.width().unwrap_or_default())
    }

    fn breaks(&self, _lines: &str, _columns: usize) -> Vec<Vec<usize>> {
        Vec::new()
    }
}

/// Who measures for a text.
#[derive(Debug)]
pub struct Judge(pub Box<dyn Measure>);

impl Default for Judge {
    fn default() -> Self {
        Self(Box::new(Grid))
    }
}
