//! A place as the user types it.

use fdash_domain::{EntryName, RootId, VfsPath};

use crate::place::Place;

/// The typed text names no place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotAPlace;

/// Reads `/root/a/b`, also with a slash at the end, names that the escaped form would refuse, or a Windows path
/// (`C:\a\b`), whose drive is a root.
pub fn typed_place(text: &str) -> Result<Place, NotAPlace> {
    let text = text.trim();
    let text = match windows_path(text) {
        Some(path) => path,
        None => text.to_owned(),
    };
    let text = text.trim_end_matches('/');
    if text.is_empty() {
        return Ok(None);
    }
    if let Ok(path) = VfsPath::parse_text(text) {
        return Ok(Some(path));
    }
    let mut names = text.strip_prefix('/').ok_or(NotAPlace)?.split('/');
    let root = RootId::parse(names.next().unwrap_or_default()).map_err(|_| NotAPlace)?;
    let names: Result<Vec<_>, _> = names.map(EntryName::parse).collect();
    let names = names.map_err(|_| NotAPlace)?;
    Ok(Some(VfsPath::root(root).descendant(&names)))
}

fn windows_path(text: &str) -> Option<String> {
    let (drive, rest) = text.split_once(':')?;
    let is_drive = drive.len() == 1 && drive.chars().all(|letter| letter.is_ascii_alphabetic());
    let rest = rest.replace('\\', "/");
    (is_drive && (rest.is_empty() || rest.starts_with('/')))
        .then(|| format!("/{}{rest}", drive.to_ascii_lowercase()))
}
