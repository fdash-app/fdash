//! Paths as Windows writes them: `C:\Users` for a drive, with names as they are. What Windows has no path for (the
//! inside of an archive, a configured root) keeps the text form with `\` for `/`.

use crate::entry_name::EntryName;
use crate::errors::{DomainError, DomainErrorCode};
use crate::path_style::{DriveRoot, read_text_form};
use crate::vfs_path::VfsPath;

/// Reads what was typed or pasted: a drive path as Explorer writes it (also quoted, as "Copy as path" does), or the
/// text form with `/` or `\`. A network path is refused.
pub(crate) fn read_windows(
    drives: &[DriveRoot],
    typed: &str,
) -> Result<Option<VfsPath>, DomainError> {
    let text = unquoted(typed.trim()).trim();
    if text == "\\" {
        return Ok(None);
    }
    let mut start = text.chars();
    let is_separator = |character: Option<char>| matches!(character, Some('\\' | '/'));
    if is_separator(start.next()) && is_separator(start.next()) {
        let message = "Network paths are not supported";
        return Err(DomainError::new(DomainErrorCode::Unsupported, message)
            .with_details([("reason", "networkPath".into())]));
    }
    if let Some((letter, rest)) = drive_path(text) {
        return on_drive(drives, letter, rest).map(Some);
    }
    if text.starts_with('\\') {
        return read_text_form(&text.replace('\\', "/"));
    }
    read_text_form(text)
}

fn unquoted(text: &str) -> &str {
    let inner = text
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'));
    inner.unwrap_or(text)
}

/// The letter and what follows the colon, of `C:`, `c:\a` and `\C:\a`. `C:a` is none: it is relative in Windows.
fn drive_path(text: &str) -> Option<(char, &str)> {
    let text = text.strip_prefix(['\\', '/']).unwrap_or(text);
    let mut characters = text.chars();
    let letter = characters.next().filter(char::is_ascii_alphabetic)?;
    let rest = characters.as_str().strip_prefix(':')?;
    let is_whole = rest.is_empty() || rest.starts_with(['\\', '/']);
    is_whole.then(|| (letter.to_ascii_uppercase(), rest))
}

fn on_drive(drives: &[DriveRoot], letter: char, rest: &str) -> Result<VfsPath, DomainError> {
    let Some(drive) = drives.iter().find(|drive| drive.letter == letter) else {
        let error = DomainError::new(DomainErrorCode::NotFound, format!("No drive {letter}:"));
        return Err(error.with_details([("reason", "noDrive".into())]));
    };
    let root = VfsPath::root(drive.root_id.clone());
    let rest = rest.trim_end_matches(['\\', '/']);
    let Some(inner) = rest.strip_prefix(['\\', '/']) else {
        return Ok(root);
    };
    let names = inner.split(['\\', '/']).map(|name| {
        if name.contains(':') {
            return Err(DomainError::invalid_name("A Windows name has no ':'"));
        }
        EntryName::parse(name)
    });
    Ok(root.with_segments(names.collect::<Result<Vec<_>, _>>()?))
}

/// `C:\a\b` for a path on a drive whose names can be written as they are, else the text form, with `\` where no name
/// has one.
pub(crate) fn write_windows(drives: &[DriveRoot], path: &VfsPath) -> String {
    let drive = drives.iter().find(|drive| &drive.root_id == path.root_id());
    if let Some(drive) = drive.filter(|_| path.mount().is_none())
        && let Some(names) = plain_names(path.segments())
    {
        return format!("{}:\\{}", drive.letter, names.join("\\"));
    }
    let text = path.to_string();
    if text.contains('\\') {
        text
    } else {
        text.replace('/', "\\")
    }
}

/// The names, when reading them as Windows writes them gives them back.
fn plain_names(names: &[EntryName]) -> Option<Vec<&str>> {
    let is_plain = |name: &&str| {
        !name.contains(|c: char| matches!(c, '\\' | '/' | ':') || c.is_ascii_control())
    };
    let plain = names.iter().map(|name| name.as_str().filter(is_plain));
    let plain = plain.collect::<Option<Vec<_>>>()?;
    // What is typed is trimmed at its ends.
    let last_is_trimmed = plain
        .last()
        .is_some_and(|name| name.ends_with(char::is_whitespace));
    (!last_is_trimmed).then_some(plain)
}
