//! Saves, a restart, a file that another program changed.

use fdash_file_changes::Changes;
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
    let step = edited.keep_over(theirs.to_vec()).unwrap();
    assert_eq!(in_core(theirs, 0, &[step]), edited.bytes());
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
