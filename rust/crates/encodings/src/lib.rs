//! The encodings of text files (ADR-0060): which one a file has, and how its bytes are read. The only crate that knows the
//! libraries for it; lines, the search and the text for plugins all go through it.

mod decoder;
mod encoding;
mod evidence;
mod find;

pub use decoder::TextDecoder;
pub use encoding::TextEncoding;
pub use find::{encoding_of, telling_part};
