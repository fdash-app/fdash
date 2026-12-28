//! Its field stands where that of `one.rs` does.
use super::*;

pub fn field(ui: &mut Area<Page>) {
    ui.text_field("Second").value("").on_change(|_, _| ());
}
