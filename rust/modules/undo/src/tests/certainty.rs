//! What a preview only names because something is not certain, and whom it asks before it looks.

use fdash_application::ports::AccessAction;
use fdash_application::testing::{
    CreationTimes, FixedAccessPolicy, Identities, InMemoryVfs, TestCore, test_path,
};
use fdash_domain::{DomainErrorCode, Job, RootId};

use super::operations::{copy, mkdir, mv, rename, write};
use super::previews::{NOTHING, goes_back, stays};
use super::world::World;

/// On a disk that tells neither file numbers nor creation times.
fn world_without_proofs() -> World {
    let mut core = TestCore::new(FixedAccessPolicy::allow());
    let media = InMemoryVfs::new(&test_path("/media"), core.clock.clone());
    let media = media.with_identities(Identities::None);
    core.media = media.with_creation_times(CreationTimes::None).into();
    let world = World::on(&core);
    world.put("/media/one", "first");
    world.put("/media/Docs/a", "a");
    world
}

#[test]
fn without_a_certain_proof_nothing_is_removed_and_no_folder_moves() {
    let world = world_without_proofs();
    let operations = vec![
        rename("/media/one", "1"),
        rename("/media/Docs", "Papers"),
        mkdir("/media/new"),
        write("/media/note", "text"),
    ];
    let preview = world.preview(&world.job("j1", operations));
    // Taking a file back loses nothing when it was the wrong one.
    assert_eq!(goes_back(&preview), ["rename /media/1 one"]);
    let expected = [
        "/media/note uncertain",
        "/media/new uncertain",
        "/media/Papers uncertain",
    ];
    assert_eq!(stays(&preview), expected);
}

/// The job copied a file and moved another one; `path` is denied for `action`.
fn preview_denied(action: AccessAction, path: &str) -> Option<DomainErrorCode> {
    let policy = FixedAccessPolicy::allow_but(action, test_path(path));
    let world = World::on(&TestCore::new(policy));
    world.put("/media/one", "first");
    world.put("/media/two", "second");
    world.put("/media/Docs/sub/b", "b");
    let operations = vec![
        copy("/media/two", "/media/copy"),
        mv("/media/one", "/media/out/one"),
        rename("/media/Docs", "Papers"),
    ];
    let id = world.job("j1", operations);
    world.try_preview(&id).err().map(|error| error.code)
}

#[test]
fn a_preview_needs_the_access_of_the_job_and_to_all_it_looks_at() {
    assert_eq!(preview_denied(AccessAction::Read, "/media/elsewhere"), None);
    let denied = Some(DomainErrorCode::PermissionDenied);
    // The plan of the undo has nothing to do with the copy.
    assert_eq!(preview_denied(AccessAction::Write, "/media/copy"), denied);
    // Only a look at what is there, and the list of a folder that goes back whole.
    assert_eq!(preview_denied(AccessAction::Read, "/media/out"), denied);
    let inside = preview_denied(AccessAction::Read, "/media/Papers/sub");
    assert_eq!(inside, denied);
}

#[test]
fn a_preview_waits_for_the_disk_of_the_job() {
    let core = TestCore::new(FixedAccessPolicy::allow());
    core.media.seed_file("/one", "first");
    let id = World::on(&core).job("j1", vec![rename("/media/one", "1")]);
    let first = World::on(&core).with_disk("media", 1);
    let job = first.stored(&id);
    let disks = vec![(RootId::parse("media").unwrap(), 1)];
    first.save(&Job { disks, ..job });
    let refused = World::on(&core).with_disk("media", 2).try_preview(&id);
    let details = refused.unwrap_err().details.unwrap();
    assert_eq!(details.get("reason"), Some(&"otherDisk".into()));
    assert_eq!(stays(&first.preview(&id)), NOTHING);
}
