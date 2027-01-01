//! Links in roots: each behaves as what it leads to, wherever it leads (ADR-0065). Links to folders are junctions on
//! Windows; there making any other link needs a right that the tests do not have.

use std::fs;

use fdash_application::ports::{
    BlockingRoots as _, BlockingVfs, ListOptions, ReadOptions, RenameOptions,
};
use fdash_application::testing::test_path;
use fdash_domain::{DomainErrorCode as Code, Entry, EntryKind, VfsPath};

use crate::folder::{TestFolder, code, collect, data, link_folder, list, names_of, overwriting};

/// `root/escape` leads beside the root, `root/inside` to `root/docs` and `root/dead` to a folder that is gone.
fn setup() -> TestFolder {
    let folder = TestFolder::new();
    folder.file("outside/secret.txt", "secret");
    link_folder(&folder.path("outside"), &folder.path("root/escape"));
    link_folder(&folder.path("root/docs"), &folder.path("root/inside"));
    folder.folder("gone");
    link_folder(&folder.path("gone"), &folder.path("root/dead"));
    fs::remove_dir(folder.path("gone")).unwrap();
    folder
}

fn link_of(entry: &Entry) -> (Option<VfsPath>, Option<EntryKind>) {
    assert_eq!((entry.kind, entry.child_count), (EntryKind::Symlink, None));
    let link = entry.symlink.clone().unwrap();
    (link.target, link.target_kind)
}

#[test]
fn tells_of_a_link_what_it_leads_to_and_where_that_is_in_the_storage() {
    let folder = setup();
    let vfs = folder.root();
    let entries = list(&vfs, "/media");
    assert_eq!(names_of(&entries), ["dead", "docs", "escape", "inside"]);
    let of = |index: usize| link_of(entries.get(index).unwrap());
    // Windows takes the kind from the link itself and never looks at the target.
    let folder_kind = Some(EntryKind::Directory);
    if cfg!(windows) {
        assert_eq!(of(0), (None, folder_kind));
    } else {
        assert_eq!(of(0), (None, None));
    }
    assert_eq!(of(2), (None, folder_kind));
    assert_eq!(of(3), (Some(test_path("/media/docs")), folder_kind));
    for name in ["dead", "escape", "inside"] {
        let stat = vfs.stat(&test_path(&format!("/media/{name}"))).unwrap();
        let listed = entries
            .iter()
            .find(|entry| entry.path == stat.path)
            .unwrap();
        assert_eq!(stat.symlink, listed.symlink, "{name}");
    }
}

#[test]
fn reads_and_writes_through_a_link_that_leaves_the_root() {
    let folder = setup();
    let vfs = folder.root();
    assert_eq!(names_of(&list(&vfs, "/media/escape")), ["secret.txt"]);
    let read = vfs.read(
        &test_path("/media/escape/secret.txt"),
        ReadOptions::default(),
    );
    assert_eq!(collect(read.unwrap().data).unwrap(), b"secret");
    vfs.write(
        &test_path("/media/escape/new.txt"),
        &mut data("new"),
        &overwriting(false),
    )
    .unwrap();
    vfs.mkdir(&test_path("/media/escape/made"), None).unwrap();
    assert_eq!(folder.names("outside"), ["made", "new.txt", "secret.txt"]);
    let stats = vfs.stat_followed(&test_path("/media/escape")).unwrap();
    assert_eq!(
        (stats.kind, stats.path),
        (EntryKind::Directory, test_path("/media/escape"))
    );
    let dead = vfs.list(&test_path("/media/dead"), &ListOptions::default());
    assert_eq!(code(dead), Some(Code::NotFound));
    assert_eq!(
        code(vfs.stat_followed(&test_path("/media/dead"))),
        Some(Code::NotFound)
    );
}

#[test]
fn removes_and_renames_the_link_and_never_what_is_behind_it() {
    let folder = setup();
    let vfs = folder.root();
    let renamed = test_path("/media/moved");
    vfs.rename(
        &test_path("/media/escape"),
        &renamed,
        &RenameOptions::default(),
    )
    .unwrap();
    vfs.remove(&renamed, true).unwrap();
    vfs.remove(&test_path("/media/dead"), true).unwrap();
    assert_eq!(folder.names("outside"), ["secret.txt"]);
    // A folder with links is removed without what they lead to.
    link_folder(&folder.path("outside"), &folder.path("root/docs/out"));
    vfs.remove(&test_path("/media/docs"), true).unwrap();
    assert_eq!(folder.names("outside"), ["secret.txt"]);
}

#[test]
fn keeps_confined_changes_away_from_links_inside_the_confinement() {
    let folder = setup();
    folder.folder("root/out/real");
    link_folder(&folder.path("outside"), &folder.path("root/out/linked"));
    let vfs = folder.root();
    let out = test_path("/media/out");
    let mkdir = |path| code(vfs.mkdir(&test_path(path), Some(&out)));
    assert_eq!(mkdir("/media/out/real/x"), None);
    assert_eq!(mkdir("/media/out/linked/x"), Some(Code::OutsideRoot));
    assert_eq!(mkdir("/media/docs/x"), Some(Code::OutsideRoot));
    let options = fdash_application::ports::WriteOptions {
        overwrite: true,
        confine_to: Some(out.clone()),
        ..fdash_application::ports::WriteOptions::default()
    };
    for path in ["/media/out/linked", "/media/out/linked/secret.txt"] {
        let written = vfs.write(&test_path(path), &mut data("x"), &options);
        assert_eq!(code(written), Some(Code::OutsideRoot), "{path}");
    }
    assert_eq!(folder.text("outside/secret.txt"), "secret");
    assert_eq!(folder.names("outside"), ["secret.txt"]);
    // The confinement itself may be reached through a link: the user chose that folder.
    let through = test_path("/media/escape");
    vfs.mkdir(&test_path("/media/escape/unpacked"), Some(&through))
        .unwrap();
    assert_eq!(folder.names("outside"), ["secret.txt", "unpacked"]);
}

#[test]
fn in_a_job_a_folder_that_comes_to_lead_elsewhere_is_refused() {
    let folder = setup();
    folder.file("outside/a.txt", "other");
    let roots = folder.job_roots(&[("media", "root", true)]);
    let vfs = roots.provider(test_path("/media").root_id()).unwrap();
    assert_eq!(
        names_of(
            &vfs.list(&test_path("/media/docs"), &ListOptions::default())
                .unwrap()
                .entries
        ),
        ["a.txt"]
    );
    fs::rename(folder.path("root/docs"), folder.path("root/aside")).unwrap();
    link_folder(&folder.path("outside"), &folder.path("root/docs"));
    let file = test_path("/media/docs/a.txt");
    let results = [
        code(vfs.stat(&file)),
        code(vfs.read(&file, ReadOptions::default())),
        code(vfs.remove(&file, false)),
        code(vfs.mkdir(&test_path("/media/docs/x"), None)),
    ];
    assert_eq!(results, [Some(Code::IoError); 4]);
    assert_eq!(folder.text("outside/a.txt"), "other");
    // A folder made again under the same name is where the path led before.
    fs::remove_dir(folder.path("root/docs"))
        .or_else(|_| fs::remove_file(folder.path("root/docs")))
        .unwrap();
    fs::create_dir(folder.path("root/docs")).unwrap();
    assert_eq!(code(vfs.mkdir(&test_path("/media/docs/x"), None)), None);
}

#[test]
fn a_root_that_is_read_only_stays_so_through_a_link_from_another() {
    let folder = setup();
    folder.file("kept/a.txt", "kept");
    link_folder(&folder.path("kept"), &folder.path("root/to-kept"));
    let roots = folder.job_roots(&[("media", "root", true), ("kept", "kept", false)]);
    let vfs = roots.provider(test_path("/media").root_id()).unwrap();
    let file = test_path("/media/to-kept/a.txt");
    let results = [
        code(vfs.remove(&file, false)),
        code(vfs.mkdir(&test_path("/media/to-kept/x"), None)),
        code(vfs.write(&file, &mut data("x"), &overwriting(true))),
    ];
    assert_eq!(results, [Some(Code::RootReadOnly); 3]);
    assert_eq!(folder.text("kept/a.txt"), "kept");
    // The link itself lies in a root that may be written.
    vfs.remove(&test_path("/media/to-kept"), false).unwrap();
    assert_eq!(folder.names("kept"), ["a.txt"]);
}

#[test]
fn knows_one_file_reached_through_a_link_and_directly_also_in_another_root() {
    let folder = setup();
    link_folder(&folder.path("outside"), &folder.path("root/other"));
    let roots = folder.job_roots(&[("media", "root", true), ("outside", "outside", true)]);
    let same = |a: &str, b: &str| roots.same_entry(&test_path(a), &test_path(b)).unwrap();
    assert!(same("/media/inside/a.txt", "/media/docs/a.txt"));
    assert!(same("/media/other/secret.txt", "/outside/secret.txt"));
    let entries = roots.provider(test_path("/media").root_id()).unwrap();
    let entry = entries.stat(&test_path("/media/other")).unwrap();
    assert_eq!(link_of(&entry).0, Some(test_path("/outside")));
    let lineage = |path: &str| {
        let root = test_path(path).root_id().clone();
        roots
            .provider(&root)
            .unwrap()
            .folder_lineage(&test_path(path))
            .unwrap()
    };
    assert_eq!(
        lineage("/media/inside").first(),
        lineage("/media/docs").first()
    );
}

#[cfg(unix)]
mod to_files {
    use std::os::unix::fs::symlink;
    use std::path::Path;
    use std::sync::Arc;

    use fdash_adapters::system::SystemClock;

    use super::*;

    #[test]
    fn replaces_a_link_itself_and_not_its_target() {
        let folder = setup();
        let link = folder.path("root/docs/link.txt");
        symlink(folder.path("outside/target.txt"), &link).unwrap();
        let path = test_path("/media/docs/link.txt");
        let vfs = folder.root();
        vfs.write(&path, &mut data("inside"), &overwriting(true))
            .unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_file());
        assert_eq!(folder.names("outside"), ["secret.txt"]);
    }

    #[test]
    fn makes_relative_links_to_targets_in_the_same_root_only() {
        let folder = TestFolder::new();
        let vfs = folder.root();
        let link = |path: &str, target: &str| vfs.symlink(&test_path(path), &test_path(target));
        let leads_to = |path| fs::read_link(folder.path(path)).unwrap();
        link("/media/docs/link", "/media/docs/a.txt").unwrap();
        assert_eq!(leads_to("root/docs/link"), Path::new("a.txt"));
        link("/media/docs/up", "/media/other/x").unwrap();
        assert_eq!(leads_to("root/docs/up"), Path::new("../other/x"));
        let elsewhere = link("/media/docs/bad", "/backup");
        assert_eq!(code(elsewhere), Some(Code::OutsideRoot));
        let without =
            folder.root_with(Arc::new(SystemClock), |root| root.supports_symlinks = false);
        let made = without.symlink(&test_path("/media/l"), &test_path("/media/docs"));
        assert_eq!(code(made), Some(Code::Unsupported));
    }

    #[test]
    fn copies_a_link_as_one_that_leads_to_the_same_place() {
        let folder = setup();
        folder.folder("root/deeper");
        symlink("docs/a.txt", folder.path("root/near")).unwrap();
        symlink(folder.path("outside/none"), folder.path("root/nowhere")).unwrap();
        symlink("../outside/secret.txt", folder.path("root/out")).unwrap();
        let roots = folder.job_roots(&[("media", "root", true)]);
        let leads_to = |path: &str| fs::read_link(folder.path(path)).unwrap();
        for (name, text) in [
            ("near", Path::new("../docs/a.txt").to_path_buf()),
            ("nowhere", folder.path("outside/none")),
            ("out", folder.path("outside/secret.txt")),
        ] {
            let from = test_path(&format!("/media/{name}"));
            let to = test_path(&format!("/media/deeper/{name}"));
            roots.copy_link(&from, &to).unwrap();
            assert_eq!(leads_to(&format!("root/deeper/{name}")), text, "{name}");
            assert!(roots.same_link(&from, &to).unwrap(), "{name}");
        }
        let (near, out) = (test_path("/media/near"), test_path("/media/out"));
        assert!(!roots.same_link(&near, &out).unwrap());
    }

    #[test]
    fn a_circle_of_links_and_a_link_to_nothing_lead_nowhere() {
        let folder = TestFolder::new();
        symlink("two", folder.path("root/one")).unwrap();
        symlink("one", folder.path("root/two")).unwrap();
        symlink("docs/nothing", folder.path("root/none")).unwrap();
        let vfs = folder.root();
        for name in ["one", "two", "none"] {
            let entry = vfs.stat(&test_path(&format!("/media/{name}"))).unwrap();
            assert_eq!(link_of(&entry), (None, None), "{name}");
        }
    }
}
