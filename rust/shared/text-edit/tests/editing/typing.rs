//! What an undo takes back at once, line ends, and what else typing has to do right.

use fdash_text_edit::{LineEnd, Typed};

use super::support::{input, open, read, text, type_in, units};

/// The texts that undoing everything gives, one after the other.
fn undone(edited: &mut fdash_text_edit::EditedText) -> Vec<String> {
    let mut texts = Vec::new();
    while edited.undo().is_some() {
        texts.push(text(edited));
    }
    texts
}

#[test]
fn an_undo_takes_a_word_with_the_blanks_behind_it() {
    let mut edited = open("utf-8", b"");
    type_in(&mut edited, "one two  three\nfour");
    let texts = [
        "one two  three\n",
        "one two  three",
        "one two  ",
        "one ",
        "",
    ];
    assert_eq!(undone(&mut edited), texts);
    while edited.redo().is_some() {}
    assert_eq!(text(&edited), "one two  three\nfour");
}

#[test]
fn typing_elsewhere_deleting_and_pasting_begin_a_group() {
    let mut edited = open("utf-8", b"");
    type_in(&mut edited, "ab");
    input(&mut edited, "xab", 1);
    input(&mut edited, "xa", 2);
    input(&mut edited, "x", 1);
    input(&mut edited, "xpasted", 7);
    input(&mut edited, "xpasteds", 8);
    assert_eq!(undone(&mut edited), ["xpasted", "x", "xab", "ab", ""]);
}

#[test]
fn deleting_to_the_right_is_one_group_too() {
    let mut edited = open("utf-8", b"abc");
    input(&mut edited, "bc", 0);
    input(&mut edited, "c", 0);
    assert_eq!(undone(&mut edited), ["abc"]);
}

#[test]
fn two_compositions_are_two_groups_and_one_may_hold_blanks() {
    let mut edited = open("utf-8", b"");
    for (after, composition) in [
        ("n", 1),
        ("ni h", 1),
        ("你好", 1),
        ("你好w", 2),
        ("你好我", 2),
    ] {
        let after = units(after);
        let how = Typed {
            caret: after.len(),
            composition: Some(composition),
        };
        edited.typed(&after, how).unwrap();
    }
    assert_eq!(undone(&mut edited), ["你好", ""]);
}

#[test]
fn the_cursor_goes_where_an_undo_and_a_redo_changed_the_text() {
    let mut edited = open("utf-8", "\u{feff}š š".as_bytes());
    input(&mut edited, "š xš", 3);
    assert_eq!(edited.undo().unwrap().caret, 2);
    assert_eq!(edited.redo().unwrap().caret, 3);
    input(&mut edited, "xš", 0);
    assert_eq!(edited.undo().unwrap().caret, 2);
}

#[test]
fn a_new_line_ends_as_most_lines_do() {
    for (file, line_end, is_mixed) in [
        ("", LineEnd::LineFeed, false),
        ("a\r\nb", LineEnd::ReturnAndLineFeed, false),
        ("a\rb\rc\n", LineEnd::Return, true),
        ("a\r\nb\n", LineEnd::LineFeed, true),
    ] {
        for encoding in ["utf-8", "windows-1250", "utf-16le", "utf-16be"] {
            let file = open("utf-8", file.as_bytes());
            let encoded: Vec<u8> = match encoding {
                "utf-16le" => file.bytes().iter().flat_map(|byte| [*byte, 0]).collect(),
                "utf-16be" => file.bytes().iter().flat_map(|byte| [0, *byte]).collect(),
                _ => file.bytes().to_vec(),
            };
            let mut edited = open(encoding, &encoded);
            assert_eq!(edited.units(), file.units());
            assert_eq!(edited.line_end(), line_end);
            assert_eq!(edited.has_mixed_line_ends(), is_mixed);
            let after = format!("{}\nx", text(&edited));
            input(&mut edited, &after, after.len());
            assert_eq!(read(encoding, edited.bytes()), units(&after));
        }
    }
}

#[test]
fn half_a_letter_at_the_end_of_utf_16_does_not_eat_what_is_typed_behind_it() {
    let mut edited = open("utf-16le", b"a\0b");
    assert_eq!(text(&edited), "a\u{fffd}");
    input(&mut edited, "a\u{fffd}xy", 4);
    assert_eq!(edited.bytes(), b"a\0\xfd\xffx\0y\0");
    edited.undo().unwrap();
    assert_eq!(edited.bytes(), b"a\0b");
}

#[test]
fn a_place_has_a_line_and_a_column() {
    let edited = open("utf-8", "a\r\n😀b\nc".as_bytes());
    let place = |unit| {
        let place = edited.place_of(unit);
        (place.line, place.column)
    };
    assert_eq!(
        [0, 1, 2, 4, 5, 6, 99].map(place),
        [(1, 1), (1, 2), (2, 1), (2, 2), (2, 3), (3, 1), (3, 2)]
    );
    assert_eq!(
        [0, 1, 2, 3, 9].map(|line| edited.start_of_line(line)),
        [0, 0, 2, 6, 6]
    );
}
