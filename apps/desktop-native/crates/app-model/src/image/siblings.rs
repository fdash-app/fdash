//! The images of the folder an image is in, for the next and the previous one (`siblings.ts` of the plugin).

use fdash_domain::EntryName;

use crate::listing::{Entry, NameOrder, RowKind};

const EXTENSIONS: [&str; 9] = [
    ".jpg", ".jpeg", ".png", ".gif", ".webp", ".avif", ".bmp", ".svg", ".ico",
];

/// Whether a file of this name is shown as an image.
pub fn is_image_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    let ends = |extension: &&str| lower.len() > extension.len() && lower.ends_with(*extension);
    EXTENSIONS.iter().any(ends)
}

/// The images of a folder by name, `img2` before `img10`; the shown one also when it is hidden. `order` ignores case
/// and accents ([`NameOrder::of_letters`]).
pub fn image_siblings(entries: &[Entry], shown: &EntryName, order: &NameOrder) -> Vec<EntryName> {
    let is_one = |entry: &&Entry| {
        entry.kind == RowKind::File
            && is_image_name(&entry.text())
            && (!entry.is_hidden || entry.name == *shown)
    };
    let mut images: Vec<_> = entries.iter().filter(is_one).collect();
    images.sort_by_cached_key(|entry| order.key(&entry.text()));
    images.into_iter().map(|entry| entry.name.clone()).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Previous,
    Next,
    First,
    Last,
}

/// The index after a step; the ends of the folder are felt, nothing goes around. `None` without images.
pub fn step_index(index: usize, count: usize, step: Step) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match step {
        Step::First => 0,
        Step::Last => last,
        Step::Previous => index.saturating_sub(1).min(last),
        Step::Next => (index + 1).min(last),
    })
}
