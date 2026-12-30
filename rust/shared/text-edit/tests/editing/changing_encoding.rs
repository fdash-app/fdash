//! Letters that an encoding lacks, and the change to UTF-8.

use fdash_text_edit::Typed;
use fdash_text_model::TextEncoding;

use super::support::{ENCODINGS, input, open, read, text, type_in, units};

#[test]
fn a_letter_that_the_encoding_lacks_is_said_and_the_rest_is_kept() {
    for (encoding, ..) in ENCODINGS {
        let mut edited = open(encoding, b"");
        type_in(&mut edited, "a→b→😀c");
        let has_all = ["utf-8", "utf-16le", "utf-16be"].contains(&encoding);
        let lacking: &[char] = if has_all { &[] } else { &['→', '😀'] };
        assert_eq!(edited.lacking(), lacking);
        let kept = if has_all { "a→b→😀c" } else { "abc" };
        assert_eq!(read(encoding, edited.bytes()), units(kept));
        assert!(edited.is_changed());
        let is_new = edited.change_to_utf8().is_some();
        assert_eq!(is_new, encoding != "utf-8");
        assert_eq!(edited.bytes(), "a→b→😀c".as_bytes());
        assert_eq!(edited.lacking().len(), 0);
    }
}

#[test]
fn an_undo_takes_lacking_letters_first_and_a_redo_gives_them_back() {
    let mut edited = open("iso-8859-2", b"");
    type_in(&mut edited, "ab→");
    let turned = edited.undo().unwrap();
    assert_eq!((turned.steps.len(), turned.caret), (0, 2));
    assert_eq!(text(&edited), "ab");
    assert!(edited.can_redo());
    edited.redo().unwrap();
    assert_eq!(text(&edited), "ab→");
    edited.undo().unwrap();
    edited.undo().unwrap();
    assert_eq!(text(&edited), "");
    assert!(!edited.can_undo());
}

#[test]
fn half_a_letter_waits_for_its_other_half() {
    let mut edited = open("utf-8", b"a");
    let half = [0x61, 0xd83d];
    assert_eq!(edited.typed(&half, Typed::default()), None);
    assert_eq!(edited.units(), half);
    assert_eq!(edited.lacking(), ['\u{fffd}']);
    input(&mut edited, "a😀", 3);
    assert_eq!(edited.bytes(), "a😀".as_bytes());
    assert_eq!(edited.lacking().len(), 0);
}

#[test]
fn the_change_to_utf_8_keeps_line_ends_and_is_undone() {
    let file = b"\x9a\r\n\n\r\xf8";
    let mut edited = open("windows-1250", file);
    let step = edited.change_to_utf8().unwrap();
    assert_eq!(step.encoding, Some(TextEncoding::Utf8));
    assert_eq!(edited.bytes(), "š\r\n\n\rř".as_bytes());
    type_in(&mut edited, "→");
    assert_eq!(edited.undo().unwrap().steps[0].encoding, None);
    let back = edited.undo().unwrap();
    assert_eq!(back.steps[0].encoding, Some(TextEncoding::Windows1250));
    assert_eq!(
        (edited.bytes(), text(&edited).as_str()),
        (&file[..], "š\n\n\nř")
    );
    assert!(!edited.is_changed());
    let again = edited.redo().unwrap();
    assert_eq!(again.steps[0].encoding, Some(TextEncoding::Utf8));
    assert_eq!(edited.encoding(), TextEncoding::Utf8);
    assert_eq!(edited.bytes(), "š\r\n\n\rř".as_bytes());
}

#[test]
fn the_mark_of_utf_16_goes_with_the_change() {
    let mut edited = open("utf-16be", b"\xfe\xff\0a");
    edited.change_to_utf8().unwrap();
    assert_eq!(edited.bytes(), b"a");
    edited.undo().unwrap();
    assert_eq!(edited.bytes(), b"\xfe\xff\0a");
    assert_eq!(text(&edited), "a");
}
