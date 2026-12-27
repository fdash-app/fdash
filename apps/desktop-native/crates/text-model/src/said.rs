//! What is said about a text: the key of its words and what goes into them. The words are in the dictionary both apps have,
//! under `textViewer.said`, and each app writes numbers and sizes as it does everywhere.

use fdash_contracts::{Record, TextValueCount, TextValueSize, TextValueText};
pub use fdash_contracts::{
    TextSaidDto as Said, TextSaidKeyDto as SaidKey, TextValueDto as SaidValue,
};

pub fn said(key: SaidKey) -> Said {
    said_with(key, [])
}

pub fn said_with<const N: usize>(key: SaidKey, values: [(&str, SaidValue); N]) -> Said {
    let values = values.into_iter().collect::<Record<_>>();
    Said { key, values }
}

pub const fn count(count: u64) -> SaidValue {
    SaidValue::Count(TextValueCount { count })
}

pub const fn size(bytes: u64) -> SaidValue {
    SaidValue::Size(TextValueSize { bytes })
}

pub fn text(text: &str) -> SaidValue {
    SaidValue::Text(TextValueText { text: text.into() })
}

/// Something failed for this reason.
pub fn failed(key: SaidKey, why: &str) -> Said {
    said_with(key, [("why", text(why))])
}
