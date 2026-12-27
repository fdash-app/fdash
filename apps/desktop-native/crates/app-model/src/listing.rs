//! The entries of a folder as the core listed them, prepared for sorting. Made away from the drawing thread.

use fdash_contracts::{EntryDto, EntryKind, RootDto};
use fdash_domain::{DomainError, EntryName};
use icu_collator::options::{AlternateHandling, CollatorOptions, Strength};
use icu_collator::preferences::CollationNumericOrdering;
use icu_collator::{Collator, CollatorBorrowed, CollatorPreferences};

use crate::path_dto::{from_dto, name_from_dto};
use crate::place::root_name;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    Root,
    Parent,
    Directory,
    File,
    Symlink,
    Other,
}

impl RowKind {
    /// Whether it opens as a folder (what a link leads to shows when it is opened).
    pub const fn is_folder(self) -> bool {
        matches!(self, Self::Root | Self::Directory)
    }
}

/// An entry of a folder, or a root of the overview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: EntryName,
    /// What is shown when it is not the name (a root's label).
    pub label: Option<Box<str>>,
    /// Describes the entry beside its name, such as the name of a drive's volume.
    pub secondary: Option<Box<str>>,
    pub kind: RowKind,
    pub size: Option<u64>,
    pub mtime_ms: i64,
    pub is_hidden: bool,
    pub is_read_only: bool,
    sort_key: Box<[u8]>,
}

/// What a listing says of an entry.
pub(crate) struct Listed {
    pub name: EntryName,
    pub shown: String,
    pub kind: RowKind,
    pub size: Option<u64>,
    pub mtime_ms: i64,
    pub is_hidden: bool,
}

impl Entry {
    pub fn text(&self) -> String {
        let label = self.label.as_deref().map(str::to_owned);
        label.unwrap_or_else(|| self.name.to_string())
    }

    /// The extension shown and sorted by: after the last dot, not for folders nor names like `.bashrc`.
    pub fn extension(&self) -> String {
        if self.kind.is_folder() {
            return String::new();
        }
        match self.text().rsplit_once('.') {
            Some((before, extension)) if !before.is_empty() => extension.to_owned(),
            _ => String::new(),
        }
    }

    pub fn sort_key(&self) -> &[u8] {
        &self.sort_key
    }
}

/// Orders names as people do: `file2` before `file10`, case and accents only as a last difference.
#[derive(Debug)]
pub struct NameOrder(CollatorBorrowed<'static>);

impl NameOrder {
    /// Fails only when the order's data is not built in.
    pub fn new() -> Result<Self, String> {
        Self::of_strength(Strength::Tertiary)
    }

    /// The same without case and accents: such names are equal.
    pub fn of_letters() -> Result<Self, String> {
        Self::of_strength(Strength::Primary)
    }

    fn of_strength(strength: Strength) -> Result<Self, String> {
        let mut preferences = CollatorPreferences::default();
        preferences.numeric_ordering = Some(CollationNumericOrdering::True);
        let mut options = CollatorOptions::default();
        options.strength = Some(strength);
        options.alternate_handling = Some(AlternateHandling::NonIgnorable);
        let collator = Collator::try_new(preferences, options);
        collator.map(Self).map_err(|error| error.to_string())
    }

    pub fn key(&self, text: &str) -> Box<[u8]> {
        let mut key = Vec::with_capacity(text.len() + 8);
        // Writing to a vector cannot fail.
        let _ = self.0.write_sort_key_to(text, &mut key);
        key.into_boxed_slice()
    }

    pub fn entry(&self, entry: &EntryDto) -> Result<Entry, DomainError> {
        let name = match entry.path.segments.last() {
            Some(name) => name_from_dto(name)?,
            None => EntryName::parse("")?,
        };
        Ok(self.listed(Listed {
            name,
            shown: entry.display_name.to_string_lossy().into_owned(),
            kind: match entry.kind {
                EntryKind::Directory => RowKind::Directory,
                EntryKind::File => RowKind::File,
                EntryKind::Symlink => RowKind::Symlink,
                EntryKind::Other => RowKind::Other,
            },
            size: entry.size,
            mtime_ms: entry.mtime_ms,
            is_hidden: entry.is_hidden,
        }))
    }

    pub(crate) fn listed(&self, entry: Listed) -> Entry {
        let Listed { name, shown, .. } = entry;
        Entry {
            sort_key: self.key(&shown),
            label: (name.as_str() != Some(&*shown)).then(|| shown.into()),
            name,
            secondary: None,
            kind: entry.kind,
            size: entry.size,
            mtime_ms: entry.mtime_ms,
            is_hidden: entry.is_hidden,
            is_read_only: false,
        }
    }

    pub fn root(&self, root: &RootDto) -> Result<Entry, DomainError> {
        let path = from_dto(&root.path)?;
        let label = root.label.to_string_lossy();
        let volume = root.volume_name.as_ref();
        Ok(Entry {
            sort_key: self.key(&label),
            name: root_name(&path).map_or_else(|| EntryName::parse(""), Ok)?,
            label: Some(label.into()),
            secondary: volume.map(|name| name.to_string_lossy().into()),
            kind: RowKind::Root,
            size: None,
            mtime_ms: 0,
            is_hidden: false,
            is_read_only: !root.capabilities.writable,
        })
    }
}
