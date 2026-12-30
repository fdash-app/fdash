//! Properties of paths, mounts and path keys.

use fdash_domain::{
    DriveRoot, EntryName, MAX_MOUNT_DEPTH, PathStyle, VfsPath, mount_chain, name_key,
    path_contains, path_key, path_lineage,
};
use proptest::collection::vec;
use proptest::prelude::*;

use crate::strategies::{any_name, any_path, media, names};

/// Equal part by part. `==` compares mounts by their text, which is what these tests are about.
fn same_structure(a: &VfsPath, b: &VfsPath) -> bool {
    let same_mount = match (a.mount(), b.mount()) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            a.provider_id == b.provider_id && same_structure(&a.source, &b.source)
        }
        _ => false,
    };
    a.root_id() == b.root_id() && a.segments() == b.segments() && same_mount
}

fn simple_name() -> impl Strategy<Value = EntryName> {
    "[A-Za-z0-9._-]{1,8}".prop_filter_map("no name", |name| EntryName::parse(&name).ok())
}

fn simple_path() -> impl Strategy<Value = VfsPath> {
    vec(simple_name(), 0..=4).prop_map(|names| media().with_segments(names))
}

proptest! {
    #[test]
    fn any_path_survives_its_text(path in any_path(MAX_MOUNT_DEPTH)) {
        let text = path.to_string();
        let start = format!("/{}", path.root_id());
        prop_assert!(text.starts_with(&start));
        let parsed = VfsPath::parse_text(&text).expect("the text of a path");
        prop_assert!(same_structure(&parsed, &path));
        prop_assert_eq!(parsed.mount_depth(), path.mount_depth());
        prop_assert_eq!(mount_chain(&parsed).len(), path.mount_depth());
        prop_assert_eq!(parsed.to_string(), text);
    }

    #[test]
    fn different_paths_have_different_texts(a in any_path(2), b in any_path(2)) {
        prop_assert_eq!(a.to_string() == b.to_string(), same_structure(&a, &b));
        prop_assert_eq!(a == b, same_structure(&a, &b));
    }

    #[test]
    fn whatever_parses_prints_back_unchanged(
        pieces in vec(prop::sample::select(vec![
            "/", "//", ":", "%", "%2F", "%2f", "%3A", "media", "a", "acme-zip.zip", ".", "..",
        ]), 0..=10),
    ) {
        let text = pieces.concat();
        if let Ok(path) = VfsPath::parse_text(&text) {
            prop_assert_eq!(path.to_string(), text);
        }
    }

    #[test]
    fn a_parsed_segment_is_a_plain_name(text: String) {
        if let Ok(path) = media().resolve_text(&format!("/{text}")) {
            for name in path.segments() {
                let name = name.as_bytes();
                prop_assert!(!matches!(name, b"" | b"." | b"..") && !name.contains(&0));
            }
        }
    }

    #[test]
    fn child_and_parent_are_inverse(path in any_path(1), name in any_name()) {
        let child = path.child(&name);
        prop_assert_eq!(child.parent(), Some(path.clone()));
        prop_assert!(path.is_ancestor_of(&child));
        prop_assert_eq!(path.relative_segments(&child), Some(&[name][..]));
    }

    #[test]
    fn the_lineage_ends_at_the_configured_root(path in any_path(3)) {
        let lineage: Vec<VfsPath> = path_lineage(&path).collect();
        prop_assert_eq!(lineage.first(), Some(&path));
        prop_assert_eq!(lineage.last(), Some(&VfsPath::root(path.root_id().clone())));
    }

    #[test]
    fn keys_are_exact_on_case_sensitive_roots(a in simple_path(), below in names(2), b in simple_path()) {
        for other in [a.descendant(&below), b] {
            prop_assert_eq!(path_contains(&a, &other, true), a.contains(&other));
            prop_assert_eq!(path_key(&a, true) == path_key(&other, true), a == other);
        }
    }

    #[test]
    fn keys_ignore_case_on_case_insensitive_roots(a in simple_path(), below in names(2)) {
        let upper = media()
            .resolve_text(&a.path_text().to_uppercase())
            .expect("a valid path");
        prop_assert_eq!(path_key(&upper, false), path_key(&a, false));
        prop_assert!(path_contains(&upper, &a, false));
        prop_assert!(path_contains(&upper, &a.descendant(&below), false));
    }

    #[test]
    fn names_are_one_where_their_paths_are(folder in simple_path(), one in simple_name(), other in any_name()) {
        let upper = EntryName::parse(&one.to_string().to_uppercase()).expect("a valid name");
        let path = |name: &EntryName| folder.descendant(std::slice::from_ref(name));
        for case_sensitive in [true, false] {
            for other in [&upper, &other] {
                let same_path = path_key(&path(&one), case_sensitive) == path_key(&path(other), case_sensitive);
                prop_assert_eq!(name_key(&one, case_sensitive) == name_key(other, case_sensitive), same_path);
            }
        }
        prop_assert_eq!(name_key(&one, false), name_key(&upper, false));
    }
}

/// A core's style on Windows: the root of the generated paths is the drive `C:`.
fn windows() -> PathStyle {
    let root_id = media().root_id().clone();
    PathStyle::Windows(vec![DriveRoot {
        letter: 'C',
        root_id,
    }])
}

proptest! {
    #[test]
    fn any_path_survives_what_a_style_writes(path in any_path(2)) {
        for style in [PathStyle::TextForm, windows()] {
            let shown = style.write(&path);
            let read = style.read(&shown).expect("what was written");
            // Typed text is trimmed at its ends: a name that ends in white space is no name of Windows.
            if shown.trim() == shown {
                prop_assert!(read.is_some_and(|read| same_structure(&read, &path)), "{}", shown);
            }
        }
    }
}
