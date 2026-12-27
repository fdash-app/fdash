//! What is more than one undo or its preview takes.

use super::operations::{mv, rename};
use super::previews::{goes_back, stays, world};
use crate::rules::{LeftList, Limits};

/// The rules may not use the contracts, so both declare these.
#[test]
fn the_limits_are_those_the_contract_tells() {
    let given = [Limits::default().operations, LeftList::MAX_SHOWN];
    let declared = [
        fdash_contracts::MAX_UNDO_OPERATIONS,
        fdash_contracts::MAX_LEFT_OUT,
    ];
    assert_eq!(given.map(u64::try_from), declared.map(Ok));
}

/// `Docs` holds `a`, `sub` and `sub/b`.
#[test]
fn a_preview_says_when_it_did_not_look_at_everything() {
    let world = world();
    let id = world.job("j1", vec![rename("/media/Docs", "Papers")]);
    world.edit("/media/Papers/sub/b", "mine");
    let preview = |walked| {
        let limits = Limits {
            walked,
            ..Limits::default()
        };
        world.preview_within(limits, &id).unwrap()
    };
    let whole = preview(3);
    assert!(!whole.stopped_early);
    assert_eq!(stays(&whole), ["/media/Papers folderChanged"]);
    let part = preview(2);
    assert!(part.stopped_early);
    // The worker looks at the rest.
    let (_, outcome) = world.undo(&part, None);
    assert_eq!(outcome.result.items_skipped, Some(1));
    assert!(world.tree().contains_key("/media/Papers/sub/b"));
}

#[test]
fn a_job_with_too_many_records_or_operations_is_refused() {
    let operations = vec![mv("/media/one", "/media/1"), mv("/media/two", "/media/2")];
    let world = world();
    let id = world.job("j1", operations);
    let ask = |operations, records| {
        let limits = Limits {
            operations,
            records,
            ..Limits::default()
        };
        world.preview_within(limits, &id)
    };
    assert_eq!(goes_back(&ask(2, 2).unwrap()).len(), 2);
    for refused in [ask(1, 2), ask(2, 1)] {
        let details = refused.unwrap_err().details.unwrap();
        assert_eq!(details.get("reason"), Some(&"tooLarge".into()));
    }
}
