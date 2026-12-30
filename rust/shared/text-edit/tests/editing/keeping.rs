//! Saves, a restart, a file that another program changed.

use fdash_file_changes::{Changes, sha256};
use fdash_text_edit::{EditStep, EditedText};

use super::support::{charset, input, open, text, type_in};

/// The bytes that the core makes of the steps.
fn in_core(original: &[u8], number: u64, steps: &[EditStep]) -> Vec<u8> {
    let mut changes = Changes::new(original.to_vec(), number);
    for kept in steps {
        changes.apply(kept.step.clone()).unwrap();
    }
    changes.bytes()
}

#[test]
fn undo_goes_back_over_a_save() {
    let mut edited = open("utf-8", b"a");
    let digest = *edited.saved_digest();
    type_in(&mut edited, "b");
    let saved = edited.last_number();
    type_in(&mut edited, "c");
    edited.saved(saved).unwrap();
    assert!(edited.is_changed());
    assert_ne!(*edited.saved_digest(), digest);
    edited.undo().unwrap();
    edited.undo();
    assert_eq!(text(&edited), "a");
    assert!(edited.is_changed());
    edited.redo().unwrap();
    assert!(edited.saved(99).is_err());
}

#[test]
fn a_restored_text_goes_on_with_undo_groups_and_encoding() {
    let mut edited = open("windows-1250", b"\x9a");
    let mut steps = Vec::new();
    steps.extend(input(&mut edited, "ša", 2));
    steps.extend(edited.change_to_utf8());
    steps.extend(input(&mut edited, "ša→", 3));
    steps.extend(edited.undo().unwrap().steps);
    let restored = EditedText::open(b"\x9a".to_vec(), &charset("windows-1250"), 0, steps.clone());
    let mut restored = restored.unwrap();
    assert_eq!(restored.bytes(), edited.bytes());
    assert_eq!(restored.encoding(), edited.encoding());
    for edited in [&mut edited, &mut restored] {
        edited.redo().unwrap();
        assert_eq!(text(edited), "ša→");
        input(edited, "ša→!", 4);
        edited.undo().unwrap();
        assert_eq!(text(edited), "ša→");
        edited.undo().unwrap();
        edited.undo().unwrap();
        assert_eq!(edited.bytes(), b"\x9aa");
        edited.undo().unwrap();
        assert_eq!(edited.bytes(), b"\x9a");
        assert!(edited.undo().is_none());
    }
    steps.remove(0);
    let restored = EditedText::open(b"\x9a".to_vec(), &charset("windows-1250"), 0, steps);
    assert!(restored.is_err());
}

#[test]
fn a_letter_and_its_byte_name_the_same_place() {
    let edited = open("utf-8", "\u{feff}aé\r\nb".as_bytes());
    for (unit, byte) in [(0, 3), (1, 4), (2, 6), (3, 8), (4, 9)] {
        assert_eq!(edited.byte_of(unit), byte);
        assert_eq!(edited.unit_at(byte), unit);
    }
    assert_eq!((edited.unit_at(0), edited.unit_at(99)), (0, 4));
    assert_eq!(edited.byte_of(99), 9);
}

#[test]
fn a_file_is_found_among_the_texts_that_were() {
    let mut edited = open("utf-8", b"a");
    type_in(&mut edited, "b");
    let saved = edited.last_number();
    type_in(&mut edited, "c");
    let last = edited.last_number();
    for (file, step) in [
        ("a", Some(0)),
        ("ab", Some(saved)),
        ("abc", Some(last)),
        ("abX", None),
    ] {
        assert_eq!(edited.step_of(file.as_bytes(), 0), step);
    }
    // An older text of its own is not that of a later save.
    edited.saved(saved).unwrap();
    assert_eq!(edited.step_of(b"a", saved), None);
    assert_eq!(edited.step_of(b"ab", saved), Some(saved));
    for (number, then) in [(0, "a"), (saved, "ab"), (edited.last_number(), "abc")] {
        assert_eq!(edited.digest_after(number), Some(sha256(then.as_bytes())));
    }
    assert_eq!(edited.digest_after(99), None);
}

#[test]
fn one_step_stands_for_all_since_the_save() {
    let mut edited = open("utf-8", b"one two three");
    input(&mut edited, "one 2 three", 5);
    edited.saved(edited.last_number()).unwrap();
    input(&mut edited, "one 2 tree", 7);
    input(&mut edited, "1 2 tree", 1);
    let one = edited.as_one_step();
    let number = edited.last_number();
    assert_eq!(one.step.number, number);
    assert_eq!(in_core(b"one 2 three", number - 1, &[one]), b"1 2 tree");
    // Nothing of its own is lost.
    edited.undo().unwrap();
    edited.undo().unwrap();
    edited.undo().unwrap();
    assert_eq!(text(&edited), "one two three");
}

#[test]
fn a_text_kept_over_a_foreign_change_is_one_step_and_undo_leads_to_the_file() {
    let mut edited = open("windows-1250", b"a\r\nb\r\n");
    input(&mut edited, "a\nmine→\nb\n", 7);
    let theirs = b"a\r\nb\r\ntheirs\n";
    let last = edited.last_number();
    let step = edited.keep_over(theirs.to_vec()).unwrap();
    assert_eq!(step.step.number, last + 1);
    assert_eq!(in_core(theirs, last, &[step]), edited.bytes());
    assert_eq!(text(&edited), "a\nmine→\nb\n");
    assert_eq!(edited.lacking(), ['→']);
    edited.undo().unwrap();
    assert_eq!(text(&edited), "a\nmine\nb\n");
    edited.undo().unwrap();
    assert_eq!(edited.bytes(), theirs);
    assert!(!edited.is_changed());

    let mut same = open("utf-8", b"a");
    input(&mut same, "ab", 2);
    assert_eq!(same.keep_over(b"ab".to_vec()), None);
    assert!(!same.is_changed());
}
