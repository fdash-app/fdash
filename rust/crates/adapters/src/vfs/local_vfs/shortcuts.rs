//! Tells of the shortcuts of Windows in a listing which folder of the storage they name, within a limit of time. Only
//! the shortcut is read, never what it names (`fdash_domain::folder_shortcut`).

use std::path::Path;

use fdash_application::ports::{CancelSignal, Clock};
use fdash_domain::{Entry, EntryKind, SHORTCUT_BYTES, VfsPath, folder_shortcut};
use fdash_os::text::ansi_text;

use super::super::awake_disk::DiskUse;
use super::super::platform_names::os_name;
use super::LocalVfs;
use super::place::Place;

/// Time one listing may spend on reading shortcuts before the rest stay plain files.
const BUDGET_MS: i64 = 1_000;
/// A larger file is no shortcut anybody made.
const MAX_BYTES: u64 = 1024 * 1024;

/// What one listing may still spend.
#[derive(Debug)]
pub(super) struct ShortcutReads {
    left_ms: i64,
}

impl ShortcutReads {
    pub(super) const fn new() -> Self {
        Self { left_ms: BUDGET_MS }
    }
}

fn is_shortcut(entry: &Entry) -> bool {
    let name = entry.path.name().map(ToString::to_string);
    let extension = name.as_deref().and_then(|name| name.rsplit_once('.'));
    entry.kind == EntryKind::File
        && entry.size.is_some_and(|size| size <= MAX_BYTES)
        && extension.is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("lnk"))
}

impl LocalVfs {
    /// Fills in the folder of each shortcut to one among `entries`, the items of the folder at `place`. Best effort:
    /// one that cannot be read, and those the time did not reach, stay the files they are.
    pub(super) fn tell_shortcuts(
        &self,
        reads: &mut ShortcutReads,
        place: &Place,
        entries: &mut [Entry],
        clock: &dyn Clock,
        signal: Option<&CancelSignal>,
    ) {
        let mut shortcuts = entries
            .iter_mut()
            .filter(|entry| is_shortcut(entry))
            .peekable();
        if reads.left_ms <= 0 || shortcuts.peek().is_none() {
            return;
        }
        let started = clock.elapsed();
        let deadline = started + reads.left_ms;
        self.disk.call_each(DiskUse::Metadata, &place.key, || {
            for entry in shortcuts {
                if signal.is_some_and(CancelSignal::is_cancelled) || clock.elapsed() >= deadline {
                    break;
                }
                entry.shortcut = self.shortcut_of(place, entry).map(Box::new);
            }
        });
        reads.left_ms -= clock.elapsed() - started;
    }

    fn shortcut_of(&self, place: &Place, entry: &Entry) -> Option<VfsPath> {
        let name = os_name(entry.path.name()?, &entry.path).ok()?;
        let bytes = place.folder.read_start(&name, SHORTCUT_BYTES).ok()?;
        let mut paths = folder_shortcut(&bytes).into_iter();
        paths.find_map(|path| self.places.item_at(Path::new(&path.text(&ansi_text)?)))
    }
}
