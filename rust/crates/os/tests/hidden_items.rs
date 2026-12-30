//! What the system hides.

#![expect(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    reason = "the test sets up real files"
)]

use std::ffi::OsStr;
use std::fs;

use fdash_os::fs::{Folder, ItemLooks, Root};
use tempfile::TempDir;

/// Whether a quick look and an opened item agree that `name` is hidden.
fn is_hidden(folder: &Folder, name: &str) -> bool {
    let look = ItemLooks::new(folder).look(OsStr::new(name)).unwrap();
    let stats = folder.stats_of(OsStr::new(name)).unwrap();
    assert_eq!(look, stats.look(), "{name}");
    look.is_hidden
}

fn folder_of(dir: &TempDir) -> Folder {
    Root::open(dir.path()).unwrap().folder(&[]).unwrap()
}

#[cfg(unix)]
#[test]
fn a_name_that_starts_with_a_dot_is_hidden() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join(".dotted"), "").unwrap();
    fs::write(dir.path().join("plain"), "").unwrap();
    fs::create_dir(dir.path().join(".folder")).unwrap();
    std::os::unix::fs::symlink(".dotted", dir.path().join("to-dotted")).unwrap();
    let folder = folder_of(&dir);
    assert!(is_hidden(&folder, ".dotted"));
    assert!(is_hidden(&folder, ".folder"));
    assert!(!is_hidden(&folder, "plain"));
    // A link is hidden by its own name, not by where it leads.
    assert!(!is_hidden(&folder, "to-dotted"));
}

#[cfg(windows)]
#[test]
fn only_the_attribute_hides_and_a_link_by_its_own() {
    let run = |program: &str, args: &[&str]| {
        let done = std::process::Command::new(program)
            .args(args)
            .output()
            .unwrap();
        assert!(done.status.success(), "{program} {args:?}");
    };
    let dir = TempDir::new_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let path = |name: &str| dir.path().join(name).to_str().unwrap().to_owned();
    fs::write(path(".dotted"), "").unwrap();
    fs::write(path("marked"), "").unwrap();
    fs::create_dir(path("marked-folder")).unwrap();
    fs::create_dir(path("target")).unwrap();
    for (link, target) in [("junction", "target"), ("to-marked", "marked-folder")] {
        run(
            "cmd",
            &["/d", "/c", "mklink", "/J", &path(link), &path(target)],
        );
    }
    run("attrib", &["+h", &path("marked")]);
    run("attrib", &["+h", &path("marked-folder")]);
    run("attrib", &["+h", &path("junction"), "/L"]);
    let folder = folder_of(&dir);
    assert!(!is_hidden(&folder, ".dotted"));
    assert!(is_hidden(&folder, "marked"));
    assert!(is_hidden(&folder, "marked-folder"));
    assert!(is_hidden(&folder, "junction"));
    assert!(!is_hidden(&folder, "target"));
    assert!(!is_hidden(&folder, "to-marked"));
}
