//! The layout of a drawing on a grid, where every character takes as many columns as Unicode says and every row is as high.
//! It belongs to the native app's drawing; the shared logic knows it only as a [`Layout`].

mod pointer;
mod shown_rows;
mod wrap;

use std::collections::HashMap;

use crate::layout::{Extent, Fit, Laid, Layout, PointerAct};
use crate::viewer::TextViewer;
use crate::window::rows;
use pointer::Pointer;
pub use shown_rows::{PieceMark, TextBody, TextPiece, TextRowView};
use wrap::{Row, columns_of, rows_of};

#[derive(Debug, Default)]
pub struct Grid {
    fit: Fit,
    rows: HashMap<u64, Vec<Row>>,
    pointer: Pointer,
}

impl Grid {
    fn rows(&self, id: u64) -> &[Row] {
        self.rows.get(&id).map_or(&[], Vec::as_slice)
    }

    /// The number of the row that has a byte.
    fn number_of(&self, laid: Laid, byte: u64) -> usize {
        let within = byte.saturating_sub(laid.block.from);
        let rows = self.rows(laid.id);
        rows.partition_point(|row| u64::from(row.from) <= within)
            .saturating_sub(1)
    }
}

impl Layout for Grid {
    const AT_ONCE: usize = 4;

    fn fit(&mut self, fit: Fit) {
        self.fit = fit;
    }

    fn lay(&mut self, laid: Laid) -> Extent {
        let columns = self.fit.wraps.then_some(self.fit.columns);
        let divided = rows_of(laid.block, laid.encoding, columns);
        // Counted only where rows are not wrapped: the others all fit.
        let widest = columns.is_none().then(|| {
            let widths = divided.iter();
            widths
                .map(|row| columns_of(row.bytes_in(laid.block), laid.encoding))
                .max()
        });
        let extent = Extent {
            height: rows(divided.len()),
            width: rows(widest.flatten().unwrap_or_default()),
        };
        self.rows.insert(laid.id, divided);
        extent
    }

    fn extent(&mut self, laid: Laid) -> Extent {
        self.lay(laid)
    }

    fn forget(&mut self, id: u64) {
        self.rows.remove(&id);
    }

    fn row_at(&self, laid: Laid, under: f64) -> u64 {
        let row = self.rows(laid.id).get(whole(under));
        row.map_or(laid.block.to, |row| row.place(laid.block))
    }

    fn top_of(&self, laid: Laid, byte: u64) -> f64 {
        rows(self.number_of(laid, byte))
    }

    fn left_of(&self, laid: Laid, byte: u64) -> f64 {
        let row = self.rows(laid.id).get(self.number_of(laid, byte));
        let before = row.map(|row| laid.block.slice(row.place(laid.block), byte));
        rows(columns_of(before.unwrap_or_default(), laid.encoding))
    }

    fn pointed(text: &mut TextViewer<Self>, act: PointerAct) {
        text.point(act);
    }

    fn pull(text: &mut TextViewer<Self>) {
        text.pull();
    }

    fn pull_due(&self) -> Option<u64> {
        self.pointer.pull_due
    }
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a number of rows or columns; what is below zero is none"
)]
const fn whole(number: f64) -> usize {
    number as usize
}
