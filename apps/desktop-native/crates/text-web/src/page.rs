//! The browser as the layout of a text: it divides the lines into rows, and says how high blocks are and where a byte is.

use fdash_text_model::{Extent, Fit, Laid, Layout, Spot, byte_of, lines_of, spot_of};

#[cfg(target_arch = "wasm32")]
mod browser {
    #[link(wasm_import_module = "page")]
    unsafe extern "C" {
        pub safe fn fit(wraps: bool, numbers: usize);
        /// Lays out a new block, whose lines are the text at these bytes, and answers its height in rows.
        pub safe fn lay(id: f64, from: *const u8, length: usize) -> f64;
        pub safe fn height_of(id: f64) -> f64;
        /// How many columns the widest line of a block has.
        pub safe fn width_of(id: f64) -> f64;
        pub safe fn forget(id: f64);
        /// Where the row begins that is so many rows under the top of a block: the line times 65,536 and the unit in it.
        pub safe fn row_at(id: f64, under: f64) -> f64;
        /// How many rows are over a place in its block.
        pub safe fn top_of(id: f64, line: usize, unit: usize) -> f64;
        /// How many columns are before a place in its line.
        pub safe fn left_of(id: f64, line: usize, unit: usize) -> f64;
    }
}

/// Outside of a page, for the checks of the workspace, nothing has a size.
#[cfg(not(target_arch = "wasm32"))]
mod browser {
    pub const fn fit(_wraps: bool, _numbers: usize) {}
    pub const fn lay(_id: f64, _from: *const u8, _length: usize) -> f64 {
        0.0
    }
    pub const fn height_of(_id: f64) -> f64 {
        0.0
    }
    pub const fn width_of(_id: f64) -> f64 {
        0.0
    }
    pub const fn forget(_id: f64) {}
    pub const fn row_at(_id: f64, _under: f64) -> f64 {
        0.0
    }
    pub const fn top_of(_id: f64, _line: usize, _unit: usize) -> f64 {
        0.0
    }
    pub const fn left_of(_id: f64, _line: usize, _unit: usize) -> f64 {
        0.0
    }
}

const UNITS: u64 = 65_536;

#[derive(Debug, Default)]
pub struct Page {
    wraps: bool,
}

#[expect(clippy::cast_precision_loss, reason = "blocks are counted from 1")]
const fn number(id: u64) -> f64 {
    id as f64
}

impl Page {
    fn sized(&self, id: u64, height: f64) -> Extent {
        let width = if self.wraps {
            0.0
        } else {
            browser::width_of(number(id))
        };
        Extent { height, width }
    }
}

impl Layout for Page {
    const AT_ONCE: usize = 1;

    fn fit(&mut self, fit: Fit) {
        self.wraps = fit.wraps;
        browser::fit(fit.wraps, fit.numbers);
    }

    fn lay(&mut self, laid: Laid) -> Extent {
        let lines = lines_of(laid.block, laid.encoding);
        let height = browser::lay(number(laid.id), lines.as_ptr(), lines.len());
        self.sized(laid.id, height)
    }

    fn extent(&mut self, laid: Laid) -> Extent {
        self.sized(laid.id, browser::height_of(number(laid.id)))
    }

    fn forget(&mut self, id: u64) {
        browser::forget(number(id));
    }

    fn row_at(&self, laid: Laid, under: f64) -> u64 {
        let found = crate::whole(browser::row_at(number(laid.id), under));
        let part = |number: u64| usize::try_from(number).unwrap_or_default();
        let spot = Spot {
            line: part(found / UNITS),
            unit: part(found % UNITS),
        };
        byte_of(laid.block, laid.encoding, spot).unwrap_or(laid.block.to)
    }

    fn top_of(&self, laid: Laid, byte: u64) -> f64 {
        let spot = spot_of(laid.block, laid.encoding, byte);
        spot.map_or(0.0, |spot| {
            browser::top_of(number(laid.id), spot.line, spot.unit)
        })
    }

    fn left_of(&self, laid: Laid, byte: u64) -> f64 {
        let spot = spot_of(laid.block, laid.encoding, byte);
        spot.map_or(0.0, |spot| {
            browser::left_of(number(laid.id), spot.line, spot.unit)
        })
    }
}
