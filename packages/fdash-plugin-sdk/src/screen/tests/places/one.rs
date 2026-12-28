//! Its field stands where that of `two.rs` does.
use super::*;

pub fn field(ui: &mut Area<Page>, text: &State<String>) {
    ui.text_field("First").bind(text);
}
