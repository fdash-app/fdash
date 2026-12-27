//! What is said about a text: the key of its words and what goes into them. The words are in the app's dictionary,
//! under `textViewer.said`, and the app writes numbers and sizes as it does everywhere.

use fdash_contracts::{Record, TextValueCount, TextValueSize, TextValueText};
pub use fdash_contracts::{
    TextSaidDto as Said, TextSaidKeyDto as SaidKey, TextValueDto as SaidValue,
};

use crate::reader::ScanProgress;

pub(crate) fn said(key: SaidKey) -> Said {
    said_with(key, [])
}

pub(crate) fn said_with<const N: usize>(key: SaidKey, values: [(&str, SaidValue); N]) -> Said {
    let values = values.into_iter().collect::<Record<_>>();
    Said { key, values }
}

pub(crate) const fn count(count: u64) -> SaidValue {
    SaidValue::Count(TextValueCount { count })
}

pub(crate) const fn size(bytes: u64) -> SaidValue {
    SaidValue::Size(TextValueSize { bytes })
}

pub(crate) fn text(text: &str) -> SaidValue {
    SaidValue::Text(TextValueText { text: text.into() })
}

/// Something failed for this reason.
pub(crate) fn failed(key: SaidKey, why: &str) -> Said {
    said_with(key, [("why", text(why))])
}

/// What a scan does, or with `at` how far it is.
pub(crate) fn scanning(progress: ScanProgress, doing: SaidKey, at: SaidKey) -> Said {
    match progress.percent() {
        Some(percent) => said_with(at, [("percent", count(percent))]),
        None => said(doing),
    }
}
