//! The names tried for the conflict policy `rename` and for a copy beside its source.

use fdash_domain::{EntryName, copy_names, numbered_names};

use crate::support::name;

#[test]
fn numbers_a_name_before_its_extension() {
    for (value, expected) in [
        ("report.pdf", ["report (2).pdf", "report (3).pdf"]),
        ("folder", ["folder (2)", "folder (3)"]),
        (".env", [".env (2)", ".env (3)"]),
        ("a.tar.gz", ["a.tar (2).gz", "a.tar (3).gz"]),
    ] {
        let numbered: Vec<_> = numbered_names(&name(value)).take(2).collect();
        assert_eq!(numbered, expected.map(name));
    }
}

#[test]
fn produces_names_that_are_valid_entry_names() {
    for numbered in numbered_names(&name("x.y")).take(10) {
        assert_eq!(EntryName::from_bytes(numbered.as_bytes()), Ok(numbered));
    }
}

#[test]
fn names_a_copy_beside_its_source() {
    for (value, is_directory, expected) in [
        (
            "a.txt",
            false,
            ["a - Copy.txt", "a - Copy (2).txt", "a - Copy (3).txt"],
        ),
        (
            "v1.2",
            true,
            ["v1.2 - Copy", "v1.2 - Copy (2)", "v1.2 - Copy (3)"],
        ),
        (
            ".env",
            false,
            [".env - Copy", ".env - Copy (2)", ".env - Copy (3)"],
        ),
        (
            "a.tar.gz",
            false,
            [
                "a.tar - Copy.gz",
                "a.tar - Copy (2).gz",
                "a.tar - Copy (3).gz",
            ],
        ),
        (
            "a - Copy.txt",
            false,
            [
                "a - Copy - Copy.txt",
                "a - Copy - Copy (2).txt",
                "a - Copy - Copy (3).txt",
            ],
        ),
    ] {
        let names: Vec<_> = copy_names(&name(value), is_directory).take(3).collect();
        assert_eq!(names, expected.map(name), "{value}");
    }
}
