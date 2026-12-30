//! Examples of steps, undo, pieces and places.

#![expect(clippy::unwrap_used, reason = "a test fails with a panic")]
#![expect(clippy::indexing_slicing, reason = "a test fails with a panic")]

use std::num::NonZeroUsize;

use fdash_file_changes::{Changes, Edit, Part, Piece, Step, StepError, StepKind};
use sha2::{Digest, Sha256};

fn step(number: u64, at: u64, went: u64, came: &str, group: u64) -> Step {
    let came = came.as_bytes().to_vec();
    let kind = StepKind::Typed;
    Step {
        number,
        at,
        went,
        came,
        kind,
        group,
    }
}

fn changes(original: &str, steps: &[(u64, u64, &str, u64)]) -> Changes {
    let mut changes = Changes::new(original.as_bytes().to_vec(), 0);
    for (number, (at, went, came, group)) in (1..).zip(steps) {
        changes
            .apply(step(number, *at, *went, came, *group))
            .unwrap();
    }
    changes
}

fn text(changes: &Changes) -> String {
    String::from_utf8(changes.bytes()).unwrap()
}

fn make(changes: &mut Changes, steps: Vec<Step>) {
    assert_ne!(steps, []);
    for step in steps {
        changes.apply(step).unwrap();
    }
}

fn undo(changes: &mut Changes) {
    make(changes, changes.undo_steps());
}

fn redo(changes: &mut Changes) {
    make(changes, changes.redo_steps());
}

fn edit(changes: &Changes, most: usize) -> Edit {
    changes.edit(NonZeroUsize::new(most).unwrap())
}

fn part(original: &str, offset: usize, length: usize) -> Part {
    Part {
        offset: offset as u64,
        length: length as u64,
        sha256: Sha256::digest(&original.as_bytes()[offset..offset + length]).into(),
    }
}

#[test]
fn takes_back_and_does_again_a_group_at_once() {
    let mut changes = changes("one two", &[(7, 0, "!", 1), (0, 3, "1", 2), (2, 3, "2", 2)]);
    assert_eq!(text(&changes), "1 2!");

    undo(&mut changes);
    assert_eq!(text(&changes), "one two!");
    undo(&mut changes);
    assert_eq!(text(&changes), "one two");
    assert_eq!(changes.undo_steps(), []);
    assert!(!changes.is_changed());

    redo(&mut changes);
    redo(&mut changes);
    assert_eq!(text(&changes), "1 2!");
    assert_eq!(changes.redo_steps(), []);
    assert_eq!(changes.last_number(), 9);
}

#[test]
fn keeps_a_group_that_goes_backwards_whole() {
    let mut changes = changes("abcdef", &[(5, 1, "", 1), (4, 1, "", 1), (0, 1, "", 1)]);
    assert_eq!(text(&changes), "bcd");

    undo(&mut changes);
    assert_eq!(text(&changes), "abcdef");
}

#[test]
fn ends_the_redo_with_typing() {
    let mut changes = changes("", &[(0, 0, "a", 1)]);
    undo(&mut changes);
    changes.apply(step(3, 0, 0, "b", 1)).unwrap();
    assert_eq!(changes.redo_steps(), []);
    undo(&mut changes);
    assert_eq!(text(&changes), "");
}

#[test]
fn refuses_a_step_that_does_not_fit() {
    let mut changes = Changes::new(b"ab".to_vec(), 4);
    let outside = |at, went| {
        Err(StepError::Outside {
            at,
            went,
            length: 2,
        })
    };
    assert_eq!(changes.apply(step(5, 3, 0, "x", 1)), outside(3, 0));
    assert_eq!(changes.apply(step(5, 1, 2, "", 1)), outside(1, 2));
    assert_eq!(
        changes.apply(step(5, u64::MAX, 2, "", 1)),
        outside(u64::MAX, 2)
    );
    let order = Err(StepError::OutOfOrder {
        number: 6,
        expected: 5,
    });
    assert_eq!(changes.apply(step(6, 0, 0, "x", 1)), order);
    assert_eq!(changes.bytes(), b"ab");
    assert_eq!(changes.steps(), []);
    assert_eq!(
        changes.saved(3).unwrap_err(),
        StepError::Unknown { number: 3 }
    );
    assert_eq!(
        changes.saved(5).unwrap_err(),
        StepError::Unknown { number: 5 }
    );

    let mut last = Changes::new(Vec::new(), u64::MAX);
    assert_eq!(last.apply(step(0, 0, 0, "x", 1)), Err(StepError::TooLarge));
}

#[test]
fn tells_the_pieces_and_what_goes() {
    let original = "one two three";
    let changes = changes(original, &[(4, 3, "2", 1), (11, 0, "!", 2)]);

    let wanted = Edit {
        pieces: vec![
            Piece::Old {
                offset: 0,
                length: 4,
            },
            Piece::New { length: 1 },
            Piece::Old {
                offset: 7,
                length: 6,
            },
            Piece::New { length: 1 },
        ],
        content: b"2!".to_vec(),
        gone: vec![part(original, 4, 3)],
    };
    assert_eq!(edit(&changes, 4), wanted);

    // The shortest run goes along.
    let joined = Edit {
        pieces: vec![
            Piece::New { length: 5 },
            Piece::Old {
                offset: 7,
                length: 6,
            },
            Piece::New { length: 1 },
        ],
        content: b"one 2!".to_vec(),
        gone: vec![part(original, 0, 7)],
    };
    assert_eq!(edit(&changes, 3), joined);

    let whole = edit(&changes, 1);
    assert_eq!(whole.pieces, [Piece::New { length: 12 }]);
    assert_eq!(whole.gone, [part(original, 0, 13)]);
}

#[test]
fn hands_a_save_the_later_steps() {
    let mut page = changes("", &[(0, 0, "a", 1), (1, 0, "b", 1)]);
    // Typed and saved in the middle of a group, then the whole group taken back.
    undo(&mut page);

    let mut saved = changes("", &[(0, 0, "a", 1), (1, 0, "b", 1)]);
    page.steps()[2..]
        .iter()
        .for_each(|step| saved.apply(step.clone()).unwrap());
    let mut saved = saved.saved(1).unwrap();
    assert_eq!(saved.original(), b"a");
    assert_eq!(text(&saved), "");
    assert_eq!(saved.last_number(), 4);

    // The undo reached back over the save: it can be done again, nothing below it can be taken back.
    assert_eq!(saved.undo_steps(), []);
    redo(&mut saved);
    assert_eq!(text(&saved), "ab");
}

#[test]
fn follows_a_place() {
    let changes = changes("one two three", &[(4, 3, "second", 1), (0, 4, "", 2)]);
    assert_eq!(text(&changes), "second three");

    for (before, after) in [(0, 0), (4, 0), (5, 0), (7, 6), (8, 7), (13, 12)] {
        assert_eq!(changes.place_after(before), Some(after), "before {before}");
    }
    for (after, before) in [(0, 0), (3, 0), (6, 7), (7, 8), (12, 13)] {
        assert_eq!(changes.place_before(after), Some(before), "after {after}");
    }
    assert_eq!(changes.place_after(14), None);
    assert_eq!(changes.place_before(13), None);
}

#[test]
fn says_the_length_after_a_step_that_fits() {
    assert_eq!(step(1, 1, 2, "xyz", 1).length_after(3), Ok(4));
    let outside = Err(StepError::Outside {
        at: 2,
        went: 2,
        length: 3,
    });
    assert_eq!(step(1, 2, 2, "", 1).length_after(3), outside);
    assert_eq!(
        step(1, 0, 0, "x", 1).length_after(u64::MAX),
        Err(StepError::TooLarge)
    );
}

#[test]
fn shows_no_text_when_it_is_printed() {
    let changes = changes("original", &[(0, 0, "typed", 1)]);
    let printed = format!("{changes:?} {:?}", changes.steps());
    assert_eq!(printed.matches("bytes").count(), 2, "{printed}");
    for part in ["original", "typed", "111", "116"] {
        assert!(!printed.contains(part), "{printed}");
    }
}
