//! What the paths of drives say.

use std::path::{Component, Path, PathBuf, Prefix};

/// Whether both paths are one, also when each writes the drive another way: `D:/`, `d:\`, `\\?\D:\`.
pub(super) fn is_same_place(one: &Path, other: &Path) -> bool {
    let drive = drive_letter(one);
    one == other || drive.is_some() && drive == drive_letter(other)
}

/// The letter, in upper case, when `path` is a whole drive of Windows.
pub(super) fn drive_letter(path: &Path) -> Option<char> {
    let mut parts = path.components();
    let (Component::Prefix(drive), Some(Component::RootDir), None) =
        (parts.next()?, parts.next(), parts.next())
    else {
        return None;
    };
    match drive.kind() {
        Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
            Some(char::from(letter).to_ascii_uppercase())
        }
        _ => None,
    }
}

/// A path that nothing is at and nobody can make, for a root whose disk is not there: every call on it says
/// so, in the server and in a worker.
pub(super) fn not_connected() -> PathBuf {
    PathBuf::from(if cfg!(windows) {
        r"\\?\Volume{00000000-0000-0000-0000-000000000000}\"
    } else {
        "/proc/fdash/not-connected"
    })
}
