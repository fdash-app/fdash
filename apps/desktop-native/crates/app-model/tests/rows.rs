//! Sorting, filtering and the cursor of a listing, against what web-core answers.

#![expect(
    clippy::unwrap_used,
    reason = "tests end where their own setup is wrong"
)]

mod support;

use std::collections::HashSet;
use std::sync::Arc;

use fdash_app_model::{Entry, NameOrder, RowName, Rows, Sort, SortKey, ViewOptions};
use fdash_contracts::{Contract as _, EntryDto};
use fdash_domain::EntryName;
use support::{Vector, name_of, vectors};

fn entries_of(value: &Vector) -> Arc<[Entry]> {
    let order = NameOrder::new().unwrap();
    let entries = value.items().into_iter();
    entries
        .map(|entry| order.entry(&EntryDto::parse(entry.0).unwrap()).unwrap())
        .collect()
}

fn options(key: SortKey, descending: bool, show_hidden: bool) -> ViewOptions {
    ViewOptions {
        sort: Sort { key, descending },
        show_hidden,
    }
}

fn named(names: &[&str]) -> Rows {
    let entry = |name: &&str| {
        let kind = if name.ends_with('/') {
            "directory"
        } else {
            "file"
        };
        let name = name.trim_end_matches('/');
        let text = format!(
            r#"{{"path":{{"rootId":"r","segments":["{name}"]}},"displayName":"{name}","kind":"{kind}","size":10,"mtimeMs":0,"isHidden":false}}"#
        );
        Vector(fdash_json::Json::parse(&text).unwrap())
    };
    let order = NameOrder::new().unwrap();
    let entries = names
        .iter()
        .map(entry)
        .map(|entry| order.entry(&EntryDto::parse(entry.0).unwrap()).unwrap());
    Rows::new(entries.collect(), ViewOptions::default(), true, &order)
}

fn shown(rows: &Rows) -> Vec<String> {
    rows.shown().map(Entry::text).collect()
}

#[test]
fn sorts_as_the_web_app() {
    let sorting = vectors().get("sorting");
    let entries = entries_of(&sorting.get("entries"));
    let order = NameOrder::new().unwrap();
    let cases = sorting.get("cases").items();
    assert!(cases.len() >= 8);
    for case in cases {
        let key = SortKey::from_text(&case.get("key").text().unwrap()).unwrap();
        let descending = case.get("dir").text().unwrap() == "desc";
        let options = options(key, descending, case.get("showHidden").is_true());
        let rows = Rows::new(Arc::clone(&entries), options, false, &order);
        let expected: Vec<_> = case
            .get("names")
            .items()
            .iter()
            .filter_map(Vector::text)
            .collect();
        assert_eq!(shown(&rows), expected, "{options:?}");
    }
}

#[test]
fn a_filter_keeps_the_row_to_the_parent() {
    let rows = named(&["readme.md", "src/", "Résumé.pdf", "notes.txt"]);
    let narrowed = rows.narrowed(".txt");
    assert_eq!(shown(&narrowed), ["notes.txt"]);
    assert_eq!(narrowed.name_at(0), Some(RowName::Parent));
    assert_eq!(narrowed.len(), 2);
    assert_eq!(shown(&rows.narrowed("resu")), ["Résumé.pdf"]);
}

#[test]
fn the_cursor_starts_on_the_first_entry() {
    let rows = named(&["b", "a", "z/"]);
    assert_eq!(rows.cursor(None), Some(1));
    assert_eq!(rows.cursor(Some(&RowName::Parent)), Some(0));
    assert_eq!(rows.cursor(Some(&RowName::Entry(name_of("b")))), Some(3));
    assert_eq!(rows.cursor(Some(&RowName::Entry(name_of("gone")))), Some(1));
    assert_eq!(named(&[]).cursor(None), Some(0));
}

#[test]
fn a_lost_row_hands_the_cursor_to_its_neighbour() {
    let before = named(&["a", "b", "c", "d"]);
    let entry = |name| RowName::Entry(name_of(name));
    let on_b = entry("b");
    assert_eq!(
        before.cursor_after(&named(&["a", "d"]), Some(&on_b)),
        Some(entry("d"))
    );
    assert_eq!(
        before.cursor_after(&named(&["a"]), Some(&on_b)),
        Some(entry("a"))
    );
    assert_eq!(
        before.cursor_after(&named(&[]), Some(&on_b)),
        Some(RowName::Parent)
    );
    assert_eq!(before.cursor_after(&named(&["b"]), Some(&on_b)), None);
}

#[test]
fn a_range_leaves_the_row_to_the_parent_out() {
    let rows = named(&["a", "b", "c"]);
    assert_eq!(rows.names_between(2, 0), [name_of("a"), name_of("b")]);
    let marked: HashSet<EntryName> = [name_of("a"), name_of("c"), name_of("gone")].into();
    let total = rows.marked_total(&marked);
    assert_eq!((total.count, total.bytes), (2, 20));
}
