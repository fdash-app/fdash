//! The root id of a mounted folder: readable, made from its name, the same at every start (ADR-0064).

use std::collections::HashSet;

use unicode_normalization::UnicodeNormalization as _;
use unicode_normalization::char::is_combining_mark;

/// The longest root id.
const ID_LENGTH: usize = 32;

/// The id of a folder whose name leaves nothing to make one of.
const FALLBACK: &str = "folder";

/// The id from `name`; when that is `used`, the id from the whole `path`, and a number after that.
pub(super) fn folder_id(name: &str, path: &str, used: &HashSet<String>) -> String {
    let mut by_name = readable(name);
    by_name.truncate(ID_LENGTH);
    let by_name = whole(&by_name);
    if !used.contains(&by_name) {
        return by_name;
    }
    // The end of a long path says the most.
    let by_path = readable(path);
    let start = by_path.len().saturating_sub(ID_LENGTH);
    let by_path = whole(by_path.get(start..).unwrap_or_default());
    let mut candidates = (1_u32..).map(|number| match number {
        1 => by_path.clone(),
        number => {
            let suffix = format!("-{number}");
            let mut id = by_path.clone();
            id.truncate(ID_LENGTH - suffix.len());
            id + &suffix
        }
    });
    let free = candidates.find(|id| !used.contains(id));
    free.unwrap_or(by_path)
}

/// Lower-case letters, digits and `_`, with one `-` for whatever else stands between them. A letter with a
/// mark is taken apart first and keeps the letter. All of it is ASCII.
fn readable(text: &str) -> String {
    let mut id = String::new();
    for letter in text.nfd().filter(|part| !is_combining_mark(*part)) {
        if letter.is_ascii_alphanumeric() || letter == '_' {
            id.push(letter.to_ascii_lowercase());
        } else if !id.ends_with('-') {
            id.push('-');
        }
    }
    id
}

/// What a root id may be: it starts with a letter or a digit, and here does not end with a `-`.
fn whole(id: &str) -> String {
    let id = id.trim_start_matches(['-', '_']).trim_end_matches('-');
    if id.is_empty() { FALLBACK } else { id }.to_owned()
}
