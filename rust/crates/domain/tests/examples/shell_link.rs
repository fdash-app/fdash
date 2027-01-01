//! What is read of a shortcut of Windows.

use fdash_domain::{ShellPath, folder_shortcut};

use super::support::{Shortcut, shortcut};

fn texts(bytes: &[u8]) -> Vec<String> {
    let ansi = |bytes: &[u8]| Some(bytes.iter().map(|byte| char::from(*byte)).collect());
    let paths = folder_shortcut(bytes);
    paths
        .iter()
        .filter_map(|path: &ShellPath| path.text(&ansi))
        .collect()
}

#[test]
fn a_shortcut_to_a_folder_names_its_path_on_this_machine() {
    let local = Shortcut {
        local: Some("D:\\photos\\abc"),
        ..Shortcut::default()
    };
    assert_eq!(texts(&shortcut(&local)), ["D:\\photos\\abc"]);
    let with_rest = Shortcut {
        local: Some("D:\\"),
        rest: "photos",
        ..Shortcut::default()
    };
    assert_eq!(texts(&shortcut(&with_rest)), ["D:\\photos"]);
    let with_list = Shortcut {
        local: Some("D:\\a"),
        id_list: true,
        ..Shortcut::default()
    };
    assert_eq!(texts(&shortcut(&with_list)), ["D:\\a"]);
}

#[test]
fn takes_the_unicode_path_where_there_is_one() {
    let unicode = Shortcut {
        local: Some("D:\\?"),
        wide: Some("D:\\Příliš žluťoučký"),
        ..Shortcut::default()
    };
    assert_eq!(texts(&shortcut(&unicode)), ["D:\\Příliš žluťoučký"]);
}

#[test]
fn names_a_share_by_the_drive_it_was_connected_to_and_by_itself() {
    let network = Shortcut {
        share: Some("\\\\server\\films"),
        device: Some("Z:"),
        rest: "drama",
        ..Shortcut::default()
    };
    assert_eq!(
        texts(&shortcut(&network)),
        ["Z:\\drama", "\\\\server\\films\\drama"]
    );
}

#[test]
fn nothing_of_a_shortcut_to_a_file_or_of_anything_else() {
    let file = Shortcut {
        local: Some("D:\\a.exe"),
        to_file: true,
        ..Shortcut::default()
    };
    assert_eq!(texts(&shortcut(&file)), [""; 0]);
    assert_eq!(texts(b"just a text"), [""; 0]);
    assert_eq!(texts(&[]), [""; 0]);
    let whole = shortcut(&Shortcut {
        local: Some("D:\\a"),
        ..Shortcut::default()
    });
    assert_eq!(texts(&whole[..whole.len() - 3]), [""; 0]);
}
