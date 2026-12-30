//! Tries again to replace a file while another program holds it, as long as nobody changed it meanwhile.

use std::io::{self, ErrorKind};

use fdash_os::fs::{ItemKind, Stats};

use super::super::watched_root::WatchedRoot;
use super::place::Located;
use crate::system::retry_while_held;

/// Makes the `rename` of `source` over `target`, again for a moment while another program holds one of them. The pauses are
/// outside its calls, which alone the heartbeat watches.
///
/// Only for a rename that may replace: its caller has the user's yes to lose the target, and the source only gets another name. A
/// removal or another rename is refused at once: a caller that looked at an item, such as the last step of a move to another
/// disk, would not know what was saved into it since that look.
pub(super) fn replace_held(
    disk: &WatchedRoot,
    source: &Located,
    target: &Located,
    rename: impl FnMut() -> io::Result<()>,
) -> io::Result<()> {
    let mut seen: Option<[Option<Stats>; 2]> = None;
    retry_while_held(rename, || {
        // Windows never replaces a read-only file. One that does not tell is just being deleted.
        if target.is_read_only(disk).unwrap_or(false) {
            return false;
        }
        let (Ok(source), Ok(target)) = (look(disk, source), look(disk, target)) else {
            return false;
        };
        let now = [source, target];
        let seen = seen.get_or_insert(now);
        seen.iter().zip(&now).all(|items| match items {
            (Some(before), Some(now)) => is_unchanged(before, now),
            // One that went cannot be harmed; the next try tells what that means.
            (_, None) => true,
            (None, Some(_)) => false,
        })
    })
}

fn look(disk: &WatchedRoot, item: &Located) -> io::Result<Option<Stats>> {
    match item.stats(disk) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        found => found.map(Some),
    }
}

/// What is in a folder may change, but it has to be the same one for certain. A file without a number is known by the rest.
fn is_unchanged(before: &Stats, now: &Stats) -> bool {
    if now.kind == ItemKind::Folder {
        return before.kind == now.kind && before.is_same_item(now);
    }
    before == now
}

#[cfg(test)]
mod tests {
    use fdash_os::fs::{FileTime, ItemKind, Stats};

    use super::is_unchanged;

    fn stats(kind: ItemKind) -> Stats {
        Stats {
            is_hidden: false,
            kind,
            size: 3,
            modified: FileTime::from_ms(1),
            changed: FileTime::from_ms(2),
            created: None,
            mode: 0,
            links: 1,
            device: 1,
            inode: 7,
        }
    }

    #[test]
    fn a_file_is_unchanged_only_with_all_it_was() {
        let file = stats(ItemKind::File);
        assert!(is_unchanged(&file, &file));
        let time = FileTime::from_ms(9);
        for other in [
            Stats { size: 4, ..file },
            Stats {
                modified: time,
                ..file
            },
            Stats {
                changed: time,
                ..file
            },
            Stats { inode: 8, ..file },
            stats(ItemKind::Folder),
        ] {
            assert!(!is_unchanged(&file, &other), "{other:?}");
        }
    }

    #[test]
    fn a_folder_may_get_other_items_but_has_to_be_the_same_for_certain() {
        let folder = stats(ItemKind::Folder);
        assert!(is_unchanged(
            &folder,
            &Stats {
                modified: FileTime::from_ms(9),
                ..folder
            }
        ));
        assert!(!is_unchanged(&folder, &Stats { inode: 8, ..folder }));
        // As Windows tells of one that nobody may open just then.
        let unknown = Stats { inode: 0, ..folder };
        for (before, now) in [(unknown, folder), (folder, unknown), (unknown, unknown)] {
            assert!(!is_unchanged(&before, &now));
        }
    }
}

#[cfg(windows)]
#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "the test prepares files")]
mod changes {
    use std::fs;
    use std::io::{self, ErrorKind};
    use std::path::Path;
    use std::sync::Arc;

    use fdash_application::testing::test_path;
    use fdash_domain::RootCapabilities;

    use super::super::{LocalVfs, LocalVfsOptions};
    use super::replace_held;
    use crate::system::SystemClock;

    fn root_at(path: &Path) -> LocalVfs {
        LocalVfs::new(LocalVfsOptions {
            root: test_path("/media"),
            os_path: path.to_owned(),
            capabilities: RootCapabilities {
                writable: true,
                case_sensitive: false,
                supports_symlinks: false,
                supports_posix_permissions: false,
                name_rules: None,
            },
            clock: Arc::new(SystemClock),
            calls: Arc::default(),
            expected_disk: None,
        })
    }

    /// How often a change of `old` that replaces `target` is made when each try is refused, and how it ended. The second
    /// one also does what `other` does, as somebody else.
    fn refused_with(path: &Path, other: impl Fn(&Path)) -> (usize, ErrorKind) {
        let vfs = root_at(path);
        let [old, target] =
            ["/media/old", "/media/target"].map(|item| vfs.locate(&test_path(item)).unwrap());
        let mut tries = 0;
        let end = replace_held(vfs.disk(), &old, &target, || {
            tries += 1;
            if tries == 2 {
                other(path);
            }
            Err(io::Error::from(ErrorKind::ResourceBusy))
        });
        (tries, end.unwrap_err().kind())
    }

    fn folder() -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("old"), "old").unwrap();
        fs::write(folder.path().join("target"), "target").unwrap();
        folder
    }

    #[test]
    fn goes_on_only_while_nobody_changed_an_item() {
        for name in ["old", "target"] {
            let folder = folder();
            let save = |path: &Path| fs::write(path.join(name), "saved by somebody").unwrap();
            assert_eq!(
                refused_with(folder.path(), save),
                (2, ErrorKind::ResourceBusy)
            );
        }
        // One that went is not in the way.
        let folder = folder();
        let remove = |path: &Path| fs::remove_file(path.join("target")).unwrap();
        assert_eq!(
            refused_with(folder.path(), remove),
            (7, ErrorKind::ResourceBusy)
        );
    }

    #[test]
    fn a_read_only_target_ends_it_at_once() {
        let folder = folder();
        let target = folder.path().join("target");
        let writable = fs::metadata(&target).unwrap().permissions();
        let mut read_only = writable.clone();
        read_only.set_readonly(true);
        fs::set_permissions(&target, read_only).unwrap();
        let ended = refused_with(folder.path(), |_| ());
        fs::set_permissions(&target, writable).unwrap();
        assert_eq!(ended, (1, ErrorKind::ResourceBusy));
    }
}
