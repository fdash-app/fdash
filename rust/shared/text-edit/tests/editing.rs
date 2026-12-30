//! The editable text by examples, and against any inputs.

#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a test fails with a panic"
)]

mod editing {
    mod any_inputs;
    mod changing_encoding;
    mod keeping;
    mod shared_cases;
    mod support;
    mod typing;
}
