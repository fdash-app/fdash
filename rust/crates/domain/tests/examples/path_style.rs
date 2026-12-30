//! Typed paths, as each style reads and writes them.

use fdash_domain::{DomainErrorCode, DriveRoot, PathStyle, RootId, VfsPath};

use crate::support::path;

fn windows() -> PathStyle {
    let drive = |letter, id: &str| DriveRoot {
        letter,
        root_id: RootId::parse(id).expect("an id"),
    };
    PathStyle::Windows(vec![drive('C', "c"), drive('M', "media")])
}

fn read(style: &PathStyle, typed: &str) -> Option<VfsPath> {
    style.read(typed).expect("a path")
}

#[test]
fn what_explorer_copies_opens_the_folder() {
    let users = path("/c/Users/ann");
    for typed in [
        r"C:\Users\ann",
        r"c:\Users\ann",
        r"C:\Users\ann\",
        r#""C:\Users\ann""#,
        r#"  "C:\Users\ann\"  "#,
        "C:/Users/ann",
        r"C:\Users/ann/",
        r"\C:\Users\ann",
        "/C:/Users/ann",
        "/c/Users/ann",
        "/c/Users/ann/",
        r"\c\Users\ann",
    ] {
        assert_eq!(read(&windows(), typed), Some(users.clone()), "{typed}");
    }
}

#[test]
fn a_drive_root_is_written_with_its_backslash_and_read_without_it() {
    for typed in [r"C:\", "C:", "c:", "C:/", r"\C:\", "/c"] {
        assert_eq!(read(&windows(), typed), Some(path("/c")), "{typed}");
    }
    assert_eq!(windows().write(&path("/c")), r"C:\");
}

#[test]
fn a_backslash_alone_is_the_roots_overview() {
    for typed in [r"\", "/", r#""\""#] {
        assert_eq!(read(&windows(), typed), None, "{typed}");
    }
}

#[test]
fn names_are_read_as_they_are_written() {
    let file = read(&windows(), r"C:\100%.txt").expect("a path");
    assert_eq!(file, path("/c/100%25.txt"));
    assert_eq!(windows().write(&file), r"C:\100%.txt");
}

#[test]
fn a_root_that_stands_for_a_drive_is_written_with_its_letter() {
    assert_eq!(windows().write(&path("/media/a b")), r"M:\a b");
}

#[test]
fn what_windows_has_no_path_for_keeps_the_text_form_with_backslashes() {
    for (text, shown) in [
        ("/home/docs", r"\home\docs"),
        (
            "/c/a.zip//acme-zip.zip:/dir",
            r"\c\a.zip\\acme-zip.zip:\dir",
        ),
        ("/home/50%25", r"\home\50%25"),
    ] {
        assert_eq!(windows().write(&path(text)), shown);
        assert_eq!(read(&windows(), shown), Some(path(text)));
    }
    // A name with a backslash, as an archive may hold one, leaves the separators alone.
    let odd = path(r"/home/a.zip//acme-zip.zip:/x\y");
    assert_eq!(windows().write(&odd), odd.to_string());
}

#[test]
fn network_paths_and_unknown_drives_are_refused() {
    use DomainErrorCode::{InvalidName, NotFound, Unsupported, ValidationError};
    for (typed, expected) in [
        (r"\\server\share", Unsupported),
        ("//server/share", Unsupported),
        (r#""\\server\share""#, Unsupported),
        (r"\\?\C:\a", Unsupported),
        (r"D:\a", NotFound),
        (r"C:\a\\b", InvalidName),
        (r"C:\a\..\b", InvalidName),
        (r"C:\a:stream", InvalidName),
        ("C:a", ValidationError),
        ("", ValidationError),
    ] {
        let error = windows().read(typed).expect_err(typed);
        assert_eq!(error.code, expected, "{typed}");
    }
}

#[test]
fn the_text_form_reads_what_it_did_before() {
    let style = PathStyle::TextForm;
    assert_eq!(read(&style, "/"), None);
    assert_eq!(read(&style, " /media/a/ "), Some(path("/media/a")));
    let mount = path("/media/a.zip//acme-zip.zip:/");
    assert_eq!(read(&style, "/media/a.zip//acme-zip.zip:/"), Some(mount));
    for typed in [r"C:\Users", r"\media", r#""/media""#] {
        assert!(style.read(typed).is_err(), "{typed}");
    }
}
