//! Any steps, undos, redos and saves against a plain vector of bytes.

#![expect(clippy::unwrap_used, reason = "a test fails with a panic")]
#![expect(clippy::indexing_slicing, reason = "a test fails with a panic")]
#![expect(
    clippy::cast_possible_truncation,
    reason = "the places of these small texts fit every usize"
)]

use std::num::NonZeroUsize;

use fdash_file_changes::{Changes, Edit, Piece, Step, StepKind};
use proptest::prelude::*;
use sha2::{Digest, Sha256};

#[derive(Debug, Clone)]
enum Act {
    Type {
        at: u16,
        went: u8,
        came: Vec<u8>,
        goes_on: bool,
    },
    Undo,
    Redo,
}

fn act() -> impl Strategy<Value = Act> {
    let came = prop::collection::vec(any::<u8>(), 0..6);
    prop_oneof![
        4 => (any::<u16>(), 0..6_u8, came, any::<bool>())
            .prop_map(|(at, went, came, goes_on)| Act::Type { at, went, came, goes_on }),
        1 => Just(Act::Undo),
        1 => Just(Act::Redo),
    ]
}

/// Steps as anybody may send them, most of which fit no stack.
fn any_step() -> impl Strategy<Value = (u64, u64, Vec<u8>, StepKind, u64)> {
    let kind = prop_oneof![
        Just(StepKind::Typed),
        Just(StepKind::Undo),
        Just(StepKind::Redo)
    ];
    let place = prop_oneof![8 => 0..30_u64, 1 => Just(u64::MAX)];
    let came = prop::collection::vec(any::<u8>(), 0..5);
    (place.clone(), place, came, kind, 0..3_u64)
}

/// The text and what undo and redo have to give, as whole texts.
#[derive(Default)]
struct Model {
    text: Vec<u8>,
    undo: Vec<Vec<u8>>,
    redo: Vec<Vec<u8>>,
    group: u64,
    typed_last: bool,
}

impl Model {
    fn act(&mut self, changes: &mut Changes, act: &Act) {
        let steps = match act {
            Act::Type {
                at,
                went,
                came,
                goes_on,
            } => {
                let at = usize::from(*at) % (self.text.len() + 1);
                let went = usize::from(*went).min(self.text.len() - at);
                if !(*goes_on && self.typed_last) {
                    self.group += 1;
                    self.undo.push(self.text.clone());
                }
                self.redo.clear();
                self.text.splice(at..at + went, came.iter().copied());
                vec![Step {
                    number: changes.last_number() + 1,
                    at: at as u64,
                    went: went as u64,
                    came: came.clone(),
                    kind: StepKind::Typed,
                    group: self.group,
                }]
            }
            Act::Undo => {
                let steps = changes.undo_steps();
                assert_eq!(!steps.is_empty(), !self.undo.is_empty());
                if let Some(then) = self.undo.pop() {
                    self.redo.push(std::mem::replace(&mut self.text, then));
                }
                steps
            }
            Act::Redo => {
                let steps = changes.redo_steps();
                assert_eq!(!steps.is_empty(), !self.redo.is_empty());
                if let Some(then) = self.redo.pop() {
                    self.undo.push(std::mem::replace(&mut self.text, then));
                }
                steps
            }
        };
        for step in steps {
            self.typed_last = step.kind == StepKind::Typed;
            changes.apply(step).unwrap();
        }
        assert_eq!(changes.bytes(), self.text);
        assert_eq!(changes.len(), self.text.len() as u64);
    }
}

fn run(original: &[u8], acts: &[Act]) -> (Changes, Model) {
    let mut changes = Changes::new(original.to_vec(), 0);
    let mut model = Model {
        text: original.to_vec(),
        ..Model::default()
    };
    for act in acts {
        model.act(&mut changes, act);
    }
    (changes, model)
}

/// What the core does with an edit, and what it asks of one (`file_edit_rules.rs`).
fn applied(original: &[u8], edit: &Edit) -> Vec<u8> {
    let mut text = Vec::new();
    let mut content = edit.content.as_slice();
    let (mut kept_to, mut gone) = (0, Vec::new());
    for piece in &edit.pieces {
        match *piece {
            Piece::Old { offset, length } => {
                let (offset, end) = (offset as usize, (offset + length) as usize);
                assert!(length > 0 && offset >= kept_to, "{edit:?}");
                gone.push((kept_to, offset));
                text.extend_from_slice(&original[offset..end]);
                kept_to = end;
            }
            Piece::New { length } => {
                assert!(length > 0, "{edit:?}");
                let (new, rest) = content.split_at(length as usize);
                text.extend_from_slice(new);
                content = rest;
            }
        }
    }
    assert_eq!(content, b"");
    gone.push((kept_to, original.len()));
    gone.retain(|(from, to)| from < to);
    let parts = edit.gone.iter();
    let parts: Vec<_> = parts
        .map(|part| (part.offset as usize, (part.offset + part.length) as usize))
        .collect();
    assert_eq!(parts, gone);
    for (part, (from, to)) in edit.gone.iter().zip(gone) {
        assert_eq!(
            part.sha256,
            <[u8; 32]>::from(Sha256::digest(&original[from..to]))
        );
    }
    text
}

/// Everything that can be taken back or done again, as the texts on the way.
fn walk(mut changes: Changes, group: fn(&Changes) -> Vec<Step>) -> Vec<Vec<u8>> {
    let mut texts = Vec::new();
    loop {
        let steps = group(&changes);
        if steps.is_empty() {
            return texts;
        }
        for step in steps {
            changes.apply(step).unwrap();
        }
        texts.push(changes.bytes());
    }
}

/// Takes back every group and says how many there were.
fn take_back(changes: &mut Changes) -> usize {
    let mut groups = 0;
    loop {
        let steps = changes.undo_steps();
        if steps.is_empty() {
            return groups;
        }
        for step in steps {
            changes.apply(step).unwrap();
        }
        groups += 1;
    }
}

proptest! {
    #[test]
    fn gives_the_bytes_of_a_vector(
        original in prop::collection::vec(any::<u8>(), 0..40),
        acts in prop::collection::vec(act(), 0..60),
        most in 1..6_usize,
    ) {
        let (changes, model) = run(&original, &acts);
        for most in [most, 1_000] {
            let edit = changes.edit(NonZeroUsize::new(most).unwrap());
            prop_assert!(edit.pieces.len() <= most && edit.gone.len() <= most, "{edit:?}");
            prop_assert_eq!(applied(&original, &edit), model.text.clone());
        }
        prop_assert_eq!(changes.is_changed(), {
            let whole = Piece::Old { offset: 0, length: original.len() as u64 };
            let pieces = changes.edit(NonZeroUsize::MAX).pieces;
            !(pieces == [whole] || (original.is_empty() && pieces.is_empty()))
        });
    }

    #[test]
    fn takes_back_everything_and_does_it_again(
        original in prop::collection::vec(any::<u8>(), 0..40),
        acts in prop::collection::vec(act(), 0..60),
    ) {
        let (mut changes, model) = run(&original, &acts);
        let undone = take_back(&mut changes);
        prop_assert_eq!(changes.bytes(), original);
        prop_assert!(!changes.is_changed());
        for _ in 0..undone {
            for step in changes.redo_steps() {
                changes.apply(step).unwrap();
            }
        }
        prop_assert_eq!(changes.bytes(), model.text);
    }

    #[test]
    fn reads_the_list_back_with_both_stacks(
        original in prop::collection::vec(any::<u8>(), 0..40),
        acts in prop::collection::vec(act(), 0..60),
    ) {
        let (changes, _) = run(&original, &acts);
        let mut read = Changes::new(original, 0);
        for step in changes.steps() {
            read.apply(step.clone()).unwrap();
        }
        prop_assert_eq!(read.bytes(), changes.bytes());
        prop_assert_eq!(walk(read.clone(), Changes::undo_steps), walk(changes.clone(), Changes::undo_steps));
        prop_assert_eq!(walk(read, Changes::redo_steps), walk(changes, Changes::redo_steps));
    }

    #[test]
    fn types_on_after_a_save_as_without_it(
        original in prop::collection::vec(any::<u8>(), 0..40),
        acts in prop::collection::vec(act(), 0..40),
        more in prop::collection::vec(act(), 0..20),
        held in any::<prop::sample::Index>(),
    ) {
        let (mut changes, mut model) = run(&original, &acts);
        let held = held.index(changes.steps().len() + 1) as u64;
        let mut saved = changes.saved(held).unwrap();
        prop_assert_eq!(saved.bytes(), changes.bytes());
        prop_assert_eq!(saved.last_number(), changes.last_number());

        for act in &more {
            let number = changes.last_number();
            model.act(&mut changes, act);
            for step in &changes.steps()[number as usize..] {
                saved.apply(step.clone()).unwrap();
            }
        }
        prop_assert_eq!(saved.bytes(), changes.bytes());
        let edit = saved.edit(NonZeroUsize::new(3).unwrap());
        prop_assert_eq!(applied(saved.original(), &edit), model.text);
        // What the stacks of the saved one give is always a step that can be made.
        walk(saved.clone(), Changes::undo_steps);
        walk(saved, Changes::redo_steps);
    }

    #[test]
    fn survives_any_step(
        original in prop::collection::vec(any::<u8>(), 0..20),
        steps in prop::collection::vec(any_step(), 0..50),
    ) {
        let mut changes = Changes::new(original.clone(), 0);
        let mut text = original;
        for (at, went, came, kind, group) in steps {
            let number = changes.last_number() + 1;
            let fits = at.checked_add(went).is_some_and(|end| end <= text.len() as u64);
            let step = Step { number, at, went, came: came.clone(), kind, group };
            prop_assert_eq!(changes.apply(step).is_ok(), fits);
            if fits {
                text.splice(at as usize..(at + went) as usize, came);
            }
            prop_assert_eq!(changes.bytes(), text.clone());
            let edit = changes.edit(NonZeroUsize::new(2).unwrap());
            prop_assert_eq!(applied(changes.original(), &edit), text.clone());
        }
        walk(changes.clone(), Changes::undo_steps);
        walk(changes, Changes::redo_steps);
    }

    #[test]
    fn follows_places(
        original in prop::collection::vec(any::<u8>(), 0..40),
        acts in prop::collection::vec(act(), 0..40),
    ) {
        let (changes, _) = run(&original, &acts);
        let after: Vec<u64> = (0..=original.len() as u64).map(|p| changes.place_after(p).unwrap()).collect();
        let before: Vec<u64> = (0..=changes.len()).map(|p| changes.place_before(p).unwrap()).collect();
        prop_assert!(after.windows(2).all(|pair| pair[0] <= pair[1]), "{after:?}");
        prop_assert!(before.windows(2).all(|pair| pair[0] <= pair[1]), "{before:?}");
        prop_assert!(after.iter().all(|place| *place <= changes.len()));
        // A byte that is kept is found again from both sides.
        let mut start = 0;
        for piece in changes.edit(NonZeroUsize::MAX).pieces {
            let length = match piece {
                Piece::Old { offset, length } => {
                    for place in 0..length {
                        prop_assert_eq!(after[(offset + place) as usize], start + place);
                        prop_assert_eq!(before[(start + place) as usize], offset + place);
                    }
                    length
                }
                Piece::New { length } => length,
            };
            start += length;
        }
    }
}

#[test]
fn works_over_many_blocks() {
    // Steps at places all over a text make far more segments than one block holds.
    let original: Vec<u8> = (0..=255).cycle().take(20_000).collect();
    let mut changes = Changes::new(original.clone(), 0);
    let mut text = original.clone();
    for number in 1..=4_000_u64 {
        let at = (number * 7_919) % (text.len() as u64 - 8);
        let (went, came) = (
            (number % 3) * (number % 5),
            vec![b'x'; (number % 4) as usize],
        );
        text.splice(at as usize..(at + went) as usize, came.iter().copied());
        let step = Step {
            number,
            at,
            went,
            came,
            kind: StepKind::Typed,
            group: number / 7,
        };
        changes.apply(step).unwrap();
    }
    assert_eq!(changes.bytes(), text);
    let edit = changes.edit(NonZeroUsize::new(1_000).unwrap());
    assert!(edit.pieces.len() <= 1_000 && edit.gone.len() <= 1_000);
    assert_eq!(applied(&original, &edit), text);
    take_back(&mut changes);
    assert_eq!(changes.bytes(), original);
    assert!(!changes.is_changed());
}
