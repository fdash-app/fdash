//! The names made beside a name that is taken: `name (2).ext` for the conflict policy `rename`, and
//! `name - Copy.ext` for a copy into the folder of its source.

use crate::entry_name::EntryName;

text_enum! {
    /// How a plan handles a target that already exists.
    ConflictPolicy {
        Ask = "ask",
        Overwrite = "overwrite",
        Skip = "skip",
        Rename = "rename",
        OverwriteIfNewer = "overwriteIfNewer",
    }
}

text_enum! {
    /// The user's answer to a conflict question when the policy is `ask`.
    ConflictResolution {
        Overwrite = "overwrite",
        Skip = "skip",
        Rename = "rename",
    }
}

/// The candidate names for the `rename` policy: `name (2).ext`, `name (3).ext`, ... The caller checks
/// existence; this function is pure. All of them instead of the one with a number (`numberedName`), so
/// that nobody can ask for a number below 2.
pub fn numbered_names(name: &EntryName) -> impl Iterator<Item = EntryName> {
    let (stem, extension) = name.split_extension();
    // Appending " (n)" to a valid name keeps it valid: no NUL or dot-only name is made.
    (2_u64..).map(move |number| {
        EntryName::from_valid([stem, format!(" ({number})").as_bytes(), extension].concat())
    })
}

/// The candidate names of a copy that stays in its folder, the same on every system: `name - Copy.ext`,
/// `name - Copy (2).ext`, ... The suffix of a folder stands at the end of its whole name, also one with
/// a dot. The caller checks existence; this function is pure.
pub fn copy_names(name: &EntryName, is_directory: bool) -> impl Iterator<Item = EntryName> {
    let (stem, extension) = if is_directory {
        (name.as_bytes(), &[][..])
    } else {
        name.split_extension()
    };
    let numbers = (2_u64..).map(|number| format!(" ({number})"));
    // Appending to a valid name keeps it valid, as in `numbered_names`.
    std::iter::once(String::new())
        .chain(numbers)
        .map(move |number| {
            EntryName::from_valid([stem, b" - Copy", number.as_bytes(), extension].concat())
        })
}
