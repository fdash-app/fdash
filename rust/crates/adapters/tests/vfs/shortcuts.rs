//! Shortcuts of Windows (`.lnk`) in a listing: one to a folder of the storage says which, and stays a file.

use std::fs;
use std::path::Path;

use fdash_application::ports::BlockingRoots as _;
use fdash_application::testing::test_path;
use fdash_domain::{Entry, EntryKind, VfsPath};

use fdash_application::ports::ListOptions;

use crate::folder::TestFolder;

/// A shortcut that names `path` on this machine, as MS-SHLLINK lays it out: in ASCII, the folder attribute as said.
fn shortcut(path: &Path, to_folder: bool) -> Vec<u8> {
    let number = |value: usize| u32::try_from(value).unwrap().to_le_bytes();
    let path = path.to_str().unwrap();
    assert!(path.is_ascii(), "{path}");
    let mut bytes = vec![
        0x4c, 0, 0, 0, 0x01, 0x14, 0x02, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46,
    ];
    bytes.extend(number(0x2));
    bytes.extend(number(if to_folder { 0x10 } else { 0x20 }));
    bytes.resize(0x4c, 0);
    // The header of the `LinkInfo`, then the empty rest of the path and the path.
    let header = 0x1c;
    bytes.extend(number(header + 1 + path.len() + 1));
    for value in [header, 1, 0, header + 1, 0, header] {
        bytes.extend(number(value));
    }
    bytes.push(0);
    bytes.extend(path.as_bytes());
    bytes.push(0);
    bytes
}

fn told(entries: &[Entry]) -> Vec<(String, Option<VfsPath>)> {
    let files = entries.iter().filter(|entry| entry.kind == EntryKind::File);
    let told = files.map(|entry| {
        let name = entry.path.name().unwrap().to_string();
        (name, entry.shortcut.as_deref().cloned())
    });
    told.collect()
}

#[test]
fn a_shortcut_to_a_folder_of_the_storage_says_which_and_stays_a_file() {
    let folder = TestFolder::new();
    folder.file("films/a/film.txt", "film");
    let write = |name: &str, target: &str, to_folder: bool| {
        let bytes = shortcut(&folder.path(target), to_folder);
        fs::write(folder.path(&format!("root/{name}")), bytes).unwrap();
    };
    write("a.lnk", "root/docs", true);
    write("b.LNK", "films/a", true);
    write("file.lnk", "root/docs/a.txt", false);
    write("gone.lnk", "root/gone", true);
    write("outside.lnk", "elsewhere", true);
    write("no-extension", "root/docs", true);
    folder.file("root/text.lnk", "no shortcut");
    // A path of Windows in no root, which on Linux is no path at all.
    let elsewhere = shortcut(Path::new(r"Z:\films\a"), true);
    fs::write(folder.path("root/windows.lnk"), elsewhere).unwrap();
    // As a file that a cloud client keeps elsewhere: it is not read, which would fetch it.
    write("offline.lnk", "root/docs", true);
    if cfg!(windows) {
        let mut attrib = std::process::Command::new("attrib");
        let done = attrib.arg("+o").arg(folder.path("root/offline.lnk"));
        assert!(done.status().unwrap().success());
    }
    let roots = folder.job_roots(&[("media", "root", true), ("films", "films", false)]);
    let vfs = roots.provider(test_path("/media").root_id()).unwrap();
    let docs = || Some(test_path("/media/docs"));
    let expected = [
        ("a.lnk", docs()),
        ("b.LNK", Some(test_path("/films/a"))),
        ("file.lnk", None),
        ("gone.lnk", Some(test_path("/media/gone"))),
        ("no-extension", None),
        // Linux knows no such mark.
        ("offline.lnk", if cfg!(windows) { None } else { docs() }),
        ("outside.lnk", None),
        ("text.lnk", None),
        ("windows.lnk", None),
    ];
    let listed = vfs.list(&test_path("/media"), &ListOptions::default());
    let entries = listed.unwrap().entries;
    let expected: Vec<_> = expected.map(|(name, to)| (name.to_owned(), to)).to_vec();
    assert_eq!(told(&entries), expected);
    for (name, to) in expected {
        let stat = vfs.stat(&test_path(&format!("/media/{name}"))).unwrap();
        assert_eq!(
            (stat.kind, stat.shortcut.map(|to| *to)),
            (EntryKind::File, to),
            "{name}"
        );
    }
}
