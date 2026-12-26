//! The browser as the judge of how wide text is.

use std::cell::RefCell;
use std::collections::HashMap;

use fdash_text_model::Measure;

#[cfg(target_arch = "wasm32")]
mod page {
    #[link(wasm_import_module = "page")]
    unsafe extern "C" {
        /// How many columns a character takes; below zero when only the text around it tells.
        pub safe fn columns_of(character: u32) -> i32;
        /// Breaks the lines at these bytes into rows. The answer is put into the module's input as numbers of four bytes:
        /// for each line how many places there are, and then these.
        pub safe fn break_lines(from: *const u8, length: usize, columns: usize);
    }
}

/// Outside of a page, for the tests and checks of the workspace, everything is a grid.
#[cfg(not(target_arch = "wasm32"))]
mod page {
    pub const fn columns_of(_character: u32) -> i32 {
        1
    }
    pub const fn break_lines(_from: *const u8, _length: usize, _columns: usize) {}
}

thread_local! {
    /// What the page said, which it measures once.
    static KNOWN: RefCell<HashMap<char, Option<usize>>> = RefCell::new(HashMap::new());
}

#[derive(Debug)]
pub struct Page;

impl Measure for Page {
    fn columns(&self, character: char) -> Option<usize> {
        if character.is_ascii() {
            return Some(1);
        }
        KNOWN.with_borrow_mut(|known| {
            let ask = || usize::try_from(page::columns_of(u32::from(character))).ok();
            *known.entry(character).or_insert_with(ask)
        })
    }

    fn breaks(&self, lines: &str, columns: usize) -> Vec<Vec<usize>> {
        page::break_lines(lines.as_ptr(), lines.len(), columns);
        let told = crate::taken();
        let (each, _) = told.as_chunks::<4>();
        let mut numbers = each
            .iter()
            .map(|number| usize::try_from(u32::from_le_bytes(*number)).unwrap_or_default());
        let mut breaks = Vec::new();
        while let Some(count) = numbers.next() {
            breaks.push(numbers.by_ref().take(count).collect());
        }
        breaks
    }
}
