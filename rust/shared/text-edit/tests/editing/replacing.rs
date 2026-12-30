//! Replacing parts of a text in one step.

use std::ops::Range;

use fdash_text_edit::EditedText;

use super::support::{ENCODINGS, open, read, text, type_in, units};

/// The places of a text that does not overlap itself, in units.
fn places(edited: &EditedText, found: &str) -> Vec<Range<usize>> {
    let (all, found) = (edited.units().to_vec(), units(found));
    let mut places = Vec::new();
    let mut from = 0;
    while from + found.len() <= all.len() {
        if all[from..].starts_with(&found) {
            places.push(from..from + found.len());
            from += found.len();
        } else {
            from += 1;
        }
    }
    places
}

fn replace(edited: &mut EditedText, found: &str, with: &str) {
    let places = places(edited, found);
    edited.replace(&places, &units(with));
}

#[test]
fn all_places_are_one_step_that_one_undo_takes_back() {
    let mut edited = open("utf-8", b"one two one two one");
    type_in(&mut edited, "!");
    replace(&mut edited, "one", "three");
    assert_eq!(edited.bytes(), b"three two three two three!");
    assert_eq!(text(&edited), "three two three two three!");
    assert_eq!(edited.last_number(), 2);
    assert_eq!(edited.undo().unwrap().steps.len(), 1);
    assert_eq!(edited.bytes(), b"one two one two one!");
    edited.redo().unwrap();
    assert_eq!(edited.bytes(), b"three two three two three!");
}

#[test]
fn a_replacement_of_one_letter_begins_and_ends_a_group() {
    let mut edited = open("utf-8", b"");
    type_in(&mut edited, "ab");
    edited.replace(&[2..2], &units("c"));
    type_in(&mut edited, "d");
    let mut texts = Vec::new();
    while edited.undo().is_some() {
        texts.push(text(&edited));
    }
    assert_eq!(texts, ["abc", "ab", ""]);
}

#[test]
fn what_stands_between_keeps_its_bytes_and_line_ends() {
    let mut edited = open("utf-8", b"x\r\n\xff x\n x\r x\r\n");
    replace(&mut edited, "x", "yz");
    assert_eq!(edited.bytes(), b"yz\r\n\xff yz\n yz\r yz\r\n");
    assert_eq!(edited.units(), read("utf-8", edited.bytes()));
}

#[test]
fn nothing_in_the_place_of_places_that_touch() {
    let mut edited = open("utf-8", "aaaa 😀😀 b".as_bytes());
    replace(&mut edited, "aa", "");
    replace(&mut edited, "😀", "");
    assert_eq!(edited.bytes(), b"  b");
}

#[test]
fn line_ends_do_not_run_into_each_other() {
    // Most lines end with a line feed, so a lone return before one has to become one.
    for (file, expected) in [
        (&b"\n\n\rx\n."[..], &b"\n\n\n\n."[..]),
        (&b"\n\n\rx\rx\n."[..], &b"\n\n\n\n\n."[..]),
        (
            &b"\r\n\r\n\r\n\rx\n\rx\n"[..],
            &b"\r\n\r\n\r\n\r\n\n\r\n\n"[..],
        ),
        // Most end with a return.
        (&b"\r\r\rx\n."[..], &b"\r\r\r\r."[..]),
    ] {
        let mut edited = open("utf-8", file);
        let before = text(&edited);
        replace(&mut edited, "x", "");
        assert_eq!(edited.bytes(), expected, "{file:?}");
        assert_eq!(text(&edited), before.replace('x', ""), "{file:?}");
        assert_eq!(edited.units(), read("utf-8", edited.bytes()), "{file:?}");
    }
}

#[test]
fn letters_that_the_encoding_lacks_are_in_the_text_and_in_no_step() {
    let mut edited = open("windows-1250", b"a x b x");
    replace(&mut edited, "x", "1\u{4e2d}2");
    assert_eq!(text(&edited), "a 1\u{4e2d}2 b 1\u{4e2d}2");
    assert_eq!(edited.bytes(), b"a 12 b 12");
    assert_eq!(edited.lacking(), ['\u{4e2d}']);
    edited.undo().unwrap();
    assert_eq!(text(&edited), "a 12 b 12");
    edited.undo().unwrap();
    assert_eq!(edited.bytes(), b"a x b x");
}

#[test]
fn every_encoding_reads_what_was_written() {
    for (name, ..) in ENCODINGS {
        let file = {
            let mut edited = open(name, b"");
            type_in(&mut edited, "ab ab\nab");
            edited.bytes().to_vec()
        };
        let mut edited = open(name, &file);
        replace(&mut edited, "ab", "cde");
        assert_eq!(text(&edited), "cde cde\ncde", "{name}");
        assert_eq!(edited.units(), read(name, edited.bytes()), "{name}");
    }
}

#[test]
fn places_that_are_none_change_nothing() {
    let mut edited = open("utf-8", b"abc");
    for places in [
        vec![],
        vec![std::ops::Range { start: 2, end: 1 }],
        vec![0..4],
        vec![1..2, 0..1],
    ] {
        assert_eq!(edited.replace(&places, &units("x")), None);
    }
    assert_eq!(edited.replace(&[0..1], &units("a")), None);
    assert!(!edited.can_undo());
}

#[test]
fn twenty_thousand_places_are_one_step() {
    let file = "find me 01234\n".repeat(20_000);
    let mut edited = open("utf-8", file.as_bytes());
    let places = places(&edited, "find");
    assert_eq!(places.len(), 20_000);
    edited.replace(&places, &units("found"));
    edited.undo().unwrap();
    edited.redo().unwrap();
    assert_eq!(edited.bytes().len(), file.len() + 20_000);
    assert_eq!(edited.last_number(), 3);
}
