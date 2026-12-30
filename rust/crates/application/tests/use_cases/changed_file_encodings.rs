//! The encoding of a kept text goes with its steps, so an undo brings back the bytes and how to read them.

use fdash_application::ports::KeptStep;
use fdash_application::use_cases::NewChanges;
use fdash_encodings::TextEncoding;
use fdash_file_changes::{Step, StepKind, sha256};

use super::changed_files::{Editing, IN_ROOT, new, reason, typed};

const OLD: TextEncoding = TextEncoding::Windows1250;
const NEW: TextEncoding = TextEncoding::Utf8;
/// `př` in Windows-1250, and with an `i` after it.
const FILE: &[u8] = b"p\xf8";
const TYPED: &[u8] = b"p\xf8i";

/// The step `number` that puts `came` in the place of the letter `ř`, which has `went` bytes.
fn recoded(number: u64, went: u64, came: &[u8], encoding: TextEncoding) -> KeptStep {
    KeptStep {
        step: Step {
            went,
            came: came.to_vec(),
            ..typed(number, 1, "")
        },
        encoding: Some(encoding),
    }
}

/// "Change to UTF-8" after a letter was typed.
fn to_utf8() -> Vec<KeptStep> {
    vec![typed(1, 2, "i").into(), recoded(2, 1, "ř".as_bytes(), NEW)]
}

/// Takes it back.
fn back() -> KeptStep {
    let mut back = recoded(3, 2, b"\xf8", OLD);
    back.step.kind = StepKind::Undo;
    back.step.group = 2;
    back
}

fn opened(steps: Vec<KeptStep>) -> NewChanges {
    NewChanges {
        original: sha256(FILE),
        encoding: Some(OLD),
        ..new(steps)
    }
}

fn editing() -> Editing {
    let editing = Editing::new();
    editing.test.core.media.edit_file(IN_ROOT, FILE);
    editing
}

#[test]
fn an_undo_after_a_reload_brings_back_the_encoding() {
    let editing = editing();
    let file = editing.try_keep(opened(to_utf8())).unwrap();
    assert_eq!(file.encoding, Some(OLD), "that of the original");
    assert_eq!(editing.read(&file), ("při".as_bytes().to_vec(), Some(NEW)));
    editing.add(&file, vec![back()]).unwrap();
    assert_eq!(editing.read(&file), (TYPED.to_vec(), Some(OLD)));
}

#[test]
fn a_save_after_the_change_gives_the_original_the_new_encoding() {
    let editing = editing();
    let file = editing.try_keep(opened(to_utf8())).unwrap();
    let job = editing.save_job(&file, 2);
    // Taken back while it is saved.
    editing.add(&file, vec![back()]).unwrap();
    editing.work(&job);
    let kept = editing.kept(&file).unwrap();
    assert_eq!((kept.encoding, kept.original.step), (Some(NEW), 2));
    assert_eq!(editing.on_disk().as_deref(), Some("při"));
    assert_eq!(editing.read(&file), (TYPED.to_vec(), Some(OLD)));

    let _ = editing.told();
    let job = editing.save_job(&file, 3);
    editing.work(&job);
    assert_eq!(editing.kept(&file), None);
    let told = editing.told();
    let end = told.iter().find(|change| change.ended.is_some()).unwrap();
    assert_eq!((end.file.encoding, end.saved_up_to), (Some(OLD), Some(3)));
}

#[test]
fn a_save_before_the_change_leaves_the_original_its_encoding() {
    let editing = editing();
    let file = editing.try_keep(opened(to_utf8())).unwrap();
    let job = editing.save_job(&file, 1);
    editing.work(&job);
    assert_eq!(editing.kept(&file).unwrap().encoding, Some(OLD));
    assert_eq!(editing.read(&file), ("při".as_bytes().to_vec(), Some(NEW)));
}

#[test]
fn a_step_with_another_encoding_is_another_step() {
    let editing = editing();
    let file = editing.try_keep(opened(to_utf8())).unwrap();
    let mut other = to_utf8();
    other[1].encoding = Some(TextEncoding::Utf16Le);
    assert_eq!(reason(editing.add(&file, other)), "stepDiffers");
    // Nor is the original read in two ways.
    let other = NewChanges {
        encoding: Some(TextEncoding::Iso88592),
        ..opened(to_utf8())
    };
    assert_eq!(reason(editing.try_keep(other)), "alreadyChanged");
}

/// Bytes that are no text in any encoding a reader would guess.
const BYTES: &[u8] = &[0x00, 0xff, 0x00, 0x80];

/// What an editor of bytes sends: `0xFF` becomes `0x00 0xFE`.
fn of_bytes(kind: StepKind, number: u64, went: u64, came: &[u8]) -> KeptStep {
    let step = Step {
        went,
        kind,
        group: 1,
        came: came.to_vec(),
        ..typed(number, 1, "")
    };
    step.into()
}

#[test]
fn bytes_that_are_no_text_are_kept_saved_and_taken_back_without_an_encoding() {
    let editing = Editing::new();
    let media = &editing.test.core.media;
    media.edit_file(IN_ROOT, BYTES);
    let changed = &[0x00, 0x00, 0xfe, 0x00, 0x80];
    let first = NewChanges {
        original: sha256(BYTES),
        encoding: None,
        ..new(vec![of_bytes(StepKind::Typed, 1, 1, &[0x00, 0xfe])])
    };
    let file = editing.try_keep(first.clone()).unwrap();
    assert_eq!(editing.read(&file), (changed.to_vec(), None));
    // The same once more is no other one, while one of text is.
    assert_eq!(editing.try_keep(first.clone()).unwrap().id, file.id);
    let as_text = NewChanges {
        encoding: Some(NEW),
        ..first
    };
    assert_eq!(reason(editing.try_keep(as_text)), "alreadyChanged");

    let job = editing.save_job(&file, 1);
    editing
        .add(&file, vec![of_bytes(StepKind::Undo, 2, 2, &[0xff])])
        .unwrap();
    editing.work(&job);
    assert_eq!(media.read_bytes(IN_ROOT).as_deref(), Some(&changed[..]));
    let kept = editing.kept(&file).unwrap();
    assert_eq!((kept.encoding, kept.original.step), (None, 1));
    assert_eq!(editing.read(&file), (BYTES.to_vec(), None));

    let job = editing.save_job(&file, 2);
    editing.work(&job);
    assert_eq!(media.read_bytes(IN_ROOT).as_deref(), Some(BYTES));
    assert_eq!(editing.kept(&file), None);
}
