//! Folders on the way back: which ones an undo makes again, and which ones it does not need.

use fdash_domain::Operation;

use super::operations::{mkdir, mv};
use super::previews::{goes_back, preview_after, stays};

/// The folder went to another one and from there to the other disk, so an undo makes it there again for a while.
fn over_another_folder() -> Vec<Operation> {
    vec![
        mkdir("/media/new"),
        mv("/media/Docs", "/media/new/Docs"),
        mv("/media/new/Docs", "/backup/Docs"),
    ]
}

/// As after an undo that was killed, or when the user took all back by hand.
#[test]
fn no_folder_is_made_only_for_what_is_back_already() {
    for is_new_there in [true, false] {
        let (.., preview) = preview_after(over_another_folder(), |world| {
            world.put("/media/Docs/a", "a");
            world.put("/media/Docs/sub/b", "b");
            world.remove("/backup/Docs");
            if !is_new_there {
                world.remove("/media/new");
            }
        });
        let expected: &[&str] = if is_new_there {
            &["delete /media/new"]
        } else {
            &[]
        };
        assert_eq!(goes_back(&preview), expected);
        assert_eq!(
            stays(&preview),
            ["/backup/Docs/a gone", "/backup/Docs/sub/b gone"]
        );
    }
}

#[test]
fn a_folder_that_the_job_removed_comes_back_also_empty() {
    let (world, _, preview) = preview_after(over_another_folder(), |world| {
        world.put_folder("/media/Docs");
        world.remove("/backup/Docs");
    });
    // The user's folder does not have `sub`, so it is not the whole one.
    let made = ["mkdir /media/new/Docs", "mkdir /media/new/Docs/sub"];
    assert_eq!(goes_back(&preview), made);
    let (_, outcome) = world.undo(&preview, None);
    assert_eq!(outcome.result.items_skipped, None);

    let (world, _, preview) = preview_after(vec![mv("/media/Docs", "/backup/Docs")], |world| {
        world.remove("/backup/Docs/a");
        world.remove("/backup/Docs/sub/b");
    });
    world.undo(&preview, None);
    assert_eq!(world.tree()["/media/Docs/sub"], "directory");
}
