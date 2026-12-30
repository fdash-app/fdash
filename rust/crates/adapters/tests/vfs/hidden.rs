//! What a listing of a folder on a disk calls hidden.

use fdash_application::ports::BlockingVfs as _;
use fdash_application::testing::test_path;

use crate::folder::{TestFolder, list};

fn hidden_names(folder: &TestFolder) -> Vec<String> {
    let entries = list(&folder.root(), "/media").into_iter();
    let hidden = entries.filter(|entry| entry.is_hidden);
    hidden
        .map(|entry| entry.path.name().unwrap().to_string())
        .collect()
}

#[test]
fn the_temporary_files_of_fdash_are_hidden_on_every_system() {
    let folder = TestFolder::new();
    let names = [
        ".fdash-partial-job-1",
        ".fdash-probe-1",
        ".fdash-tmp-1",
        ".fdash-undo-job-0",
        ".fdash-upload-1",
    ];
    for name in names {
        folder.file(&format!("root/{name}"), "");
    }
    assert_eq!(hidden_names(&folder), names);
}

#[test]
fn what_the_system_hides_is_hidden_also_when_asked_about_alone() {
    let folder = TestFolder::new();
    folder.file("root/.dotted", "");
    folder.file("root/marked", "");
    folder.hide("root/marked");
    // Linux hides by the dot and Windows by the attribute, which the helper set.
    let expected = if cfg!(windows) { "marked" } else { ".dotted" };
    assert_eq!(hidden_names(&folder), [expected]);
    let vfs = folder.root();
    let stat = |name: &str| vfs.stat(&test_path(name)).unwrap().is_hidden;
    assert_eq!(stat("/media/marked"), cfg!(windows));
    assert_eq!(stat("/media/.dotted"), cfg!(unix));
    // The root itself has no name.
    folder.hide("root");
    assert!(!stat("/media"));
}
