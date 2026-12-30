//! The editable text by examples, and against any inputs.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::single_range_in_vec_init,
    reason = "a test fails with a panic; a list of one place is meant"
)]

mod editing {
    mod any_inputs;
    mod changing_encoding;
    mod keeping;
    mod replacing;
    mod shared_cases;
    mod support;
    mod typing;
}
