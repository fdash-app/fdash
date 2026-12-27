//! Every plan of the kill matrix run and taken back, with workers killed at every change and with the user at work
//! in between.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use fdash_application::testing::InMemoryVfs;
use fdash_domain::{ConflictPolicy, ItemMark, Operation, Plan};
use fdash_job_runtime::executor::ExecutionOutcome;

use crate::support::{
    Call, Env, Kill, KillCase, KillableJob, LocalEnv, Place, Records, Tree, When, kill_cases,
    kills_of, mkdir, mv, rename, seed_kill_files, tree_of, write,
};

/// After every time the files of the tests have.
const ENDED: i64 = 1_700_000_100_000;

/// Those whose every operation can go back.
fn cases() -> Vec<KillCase> {
    let mut cases = kill_cases();
    cases.retain(|case| {
        let mut operations = case.operations.iter();
        operations.all(|it| matches!(it, Operation::Move { .. } | Operation::Rename { .. }))
    });
    cases.push(KillCase::new(
        "new folders and files",
        vec![
            mkdir("/media/new"),
            write("/media/new/a.nfo", "text"),
            mv("/media/Docs", "/media/new/Docs"),
            rename("/media/new/Docs", "Papers"),
            mkdir("/backup/new"),
            mv("/media/new/Papers", "/backup/new/Papers"),
        ],
    ));
    cases.push(KillCase::new(
        "a renamed folder in which things were renamed and moved",
        vec![
            rename("/media/Docs", "Papers"),
            rename("/media/Papers/a.txt", "z.txt"),
            mv("/media/Papers/b.txt", "/backup/b.txt"),
            mv("/backup/a.txt", "/media/Papers/sub/a.txt"),
        ],
    ));
    cases
}

type Setup = fn(&KillCase) -> Box<dyn Place>;

fn in_memory(case: &KillCase) -> Box<dyn Place> {
    let settings =
        |vfs: InMemoryVfs| vfs.with_capabilities(|root| root.case_sensitive = case.case_sensitive);
    Box::new(Env::with(100_000, settings, settings))
}

fn on_disk(_: &KillCase) -> Box<dyn Place> {
    Box::new(LocalEnv::apart())
}

/// What stood there before the job, without what it replaced for good.
struct Started {
    place: Box<dyn Place>,
    before: Tree,
    undo: Plan,
}

impl Started {
    /// Runs the job, killed where `kill` says, and plans its undo.
    fn run(setup: Setup, case: &KillCase, kill: Option<Kill>) -> Self {
        Self::run_in(setup(case), case, kill)
    }

    fn run_in(place: Box<dyn Place>, case: &KillCase, kill: Option<Kill>) -> Self {
        seed_kill_files(&*place);
        let mut before = tree_of(&*place.roots());
        let operations = case.operations.clone();
        let mut job = KillableJob::new(&*place, operations, case.policy, case.answer);
        if kill.is_some() {
            job.run(kill);
        }
        job.run(None).expect("not killed");
        let records = Records::of(&*place, &job, &case.operations);
        for lost in records.lost() {
            before.remove(&lost);
        }
        // Folders on a real disk have the time of the test.
        let ended = ENDED.max(now());
        Self {
            undo: records.undo_plan(ended),
            place,
            before,
        }
    }

    fn job(&self) -> KillableJob {
        KillableJob::of_plan(&*self.place, self.undo.clone(), None)
    }

    fn tree(&self) -> Tree {
        tree_of(&*self.place.roots())
    }
}

fn now() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    i64::try_from(since.unwrap().as_millis()).unwrap()
}

/// The time of what the user writes after the job.
pub(crate) fn later() -> i64 {
    ENDED.max(now()) + 60_000
}

fn files(tree: &Tree) -> Tree {
    let mut files = tree.clone();
    files.retain(|_, item| item != "directory");
    files
}

/// How many changes each undo makes.
fn check_undisturbed(setup: Setup) -> Vec<(KillCase, usize)> {
    let checked = cases().into_iter().map(|case| {
        let started = Started::run(setup, &case, None);
        let mut undo = started.job();
        let outcome = undo.run(None).expect("not killed");
        assert_eq!(started.tree(), started.before, "{}: {outcome:?}", case.name);
        assert_eq!(outcome.result.warnings, None, "{}", case.name);
        (case, undo.changes())
    });
    checked.collect()
}

#[test]
fn a_job_and_its_undo_leave_everything_as_it_was() {
    check_undisturbed(in_memory);
}

/// Whether the disk of these tests keeps creation times. On one that does not, an undo removes nothing and moves no folder
/// that it is not sure of: checks that here, and that it names what stays.
fn disk_keeps_births() -> bool {
    if LocalEnv::new().keeps_births() {
        return true;
    }
    for case in cases() {
        let started = Started::run(on_disk, &case, None);
        let outcome = started.job().run(None).expect("not killed");
        let (now, before) = (started.tree(), &started.before);
        let has_named = now == *before || outcome.result.warnings.is_some();
        assert!(has_named, "{}: {outcome:?}", case.name);
        let contents: Vec<_> = files(&now).into_values().collect();
        let mut lost = files(before).into_values();
        assert!(lost.all(|content| contents.contains(&content)), "{now:?}");
    }
    false
}

#[test]
fn a_job_and_its_undo_leave_everything_as_it_was_on_real_folders() {
    if disk_keeps_births() {
        check_undisturbed(on_disk);
    }
}

/// Folders that stand where the killed worker was about to make one, or did and could not say so. The next one cannot tell
/// them from a folder that the user made there since.
fn untold_folders(undo: &KillableJob, tree: &Tree) -> BTreeSet<String> {
    let begun = undo.begun_steps().into_iter();
    let folders = begun.filter(|step| step.source == step.target);
    let folders = folders.map(|step| step.target.to_string());
    let is_folder = |path: &String| tree.get(path).is_some_and(|item| item == "directory");
    folders.filter(is_folder).collect()
}

/// Whether it is the folder or something in it.
fn is_in(path: &str, folder: &str) -> bool {
    let rest = path.strip_prefix(folder);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// The folders that a warning names.
fn named(outcome: &ExecutionOutcome) -> Vec<String> {
    let warnings = outcome.result.warnings.iter().flatten();
    let texts = warnings.map(|text| format!("{text:?}"));
    let named = texts.filter_map(|text| {
        Some(
            text.rsplit_once(": ")?
                .1
                .trim_end_matches(['"', ')'])
                .to_owned(),
        )
    });
    named.collect()
}

/// Whether no content is lost, and only `stayed`, what is in them and what they are in stand where nothing was.
fn is_all_but(stayed: &[String], tree: &Tree, before: &Tree) -> bool {
    let mut new = tree.keys().filter(|path| !before.contains_key(*path));
    let mut contents = [tree, before].map(|tree| files(tree).into_values().collect::<Vec<_>>());
    for list in &mut contents {
        list.sort();
    }
    let has_stayed = |path: &String| {
        let mut stayed = stayed.iter();
        stayed.any(|folder| is_in(path, folder) || is_in(folder, path))
    };
    contents[0] == contents[1] && new.all(has_stayed)
}

/// It goes on to the same end, with one exception: an untold folder may be the user's, so it stays, or the folder that it is
/// in, and that is named.
fn check_killed(setup: Setup) {
    let mut exceptions = 0;
    for (case, changes) in check_undisturbed(setup) {
        for kill in kills_of(changes) {
            let started = Started::run(setup, &case, None);
            let mut undo = started.job();
            let at = format!("{}: {kill:?}", case.name);
            assert!(undo.run(Some(kill)).is_none(), "{at}");
            let untold = untold_folders(&undo, &started.tree());
            let outcome = undo.run(None).expect("not killed");
            let tree = started.tree();
            if tree == started.before {
                continue;
            }
            exceptions += 1;
            let mut stayed = named(&outcome);
            stayed.retain(|folder| untold.iter().any(|path| is_in(path, folder)));
            assert!(!stayed.is_empty(), "{at}: {outcome:?}");
            let is_same = is_all_but(&stayed, &tree, &started.before);
            assert!(is_same, "{at}: {outcome:?} {tree:?}");
        }
    }
    assert!(
        exceptions > 0,
        "no kill hit the moment after a folder was made"
    );
}

#[test]
fn an_undo_that_is_killed_goes_on_to_the_same_end() {
    check_killed(in_memory);
}

#[test]
fn an_undo_that_is_killed_goes_on_on_real_folders_too() {
    if disk_keeps_births() {
        check_killed(on_disk);
    }
}

/// Folders that a killed worker could not tell of may stay, and then what they stand in the way of. No file is lost.
#[test]
fn a_killed_job_that_went_on_can_be_taken_back() {
    for (case, _) in check_undisturbed(in_memory) {
        let place = in_memory(&case);
        seed_kill_files(&*place);
        let mut job = KillableJob::new(&*place, case.operations.clone(), case.policy, case.answer);
        job.run(None).expect("not killed");
        for kill in kills_of(job.changes()) {
            let started = Started::run(in_memory, &case, Some(kill));
            let outcome = started.job().run(None).expect("not killed");
            let (now, before) = (files(&started.tree()), files(&started.before));
            let at = format!("{}: {kill:?}: {outcome:?}", case.name);
            if outcome.result.items_skipped.is_none() {
                assert_eq!(now, before, "{at}");
            }
            let mut contents = [&now, &before].map(|tree| tree.values().collect::<Vec<_>>());
            for list in &mut contents {
                list.sort();
            }
            assert_eq!(contents[0], contents[1], "{at}");
        }
    }
}

/// Runs the job of these operations on `place` as it is and plans its undo.
pub(crate) fn undo_on(place: &dyn Place, operations: &[Operation]) -> Plan {
    let mut job = KillableJob::new(place, operations.to_vec(), ConflictPolicy::Skip, None);
    job.run(None).expect("not killed");
    Records::of(place, &job, operations).undo_plan(ENDED.max(now()))
}

pub(crate) fn run_undo(place: &dyn Place, undo: Plan) -> ExecutionOutcome {
    let outcome = KillableJob::of_plan(place, undo, None).run(None);
    outcome.expect("not killed")
}

/// Some programs give a file its old time back when they save it.
#[test]
fn a_written_file_with_other_bytes_stays_whatever_its_size_and_time_say() {
    for is_new_file in [false, true] {
        let place = LocalEnv::new();
        let undo = undo_on(&place, &[write("/media/a.nfo", "text")]);
        let file = place.path("media", "a.nfo");
        let time = fs::metadata(&file).unwrap().modified().unwrap();
        if is_new_file {
            // Windows gives it the creation time of the one before.
            fs::remove_file(&file).unwrap();
        }
        fs::write(&file, "mine").unwrap();
        let options = File::options().write(true).open(&file);
        options.unwrap().set_modified(time).unwrap();
        let outcome = run_undo(&place, undo);
        assert_eq!(fs::read_to_string(&file).unwrap(), "mine");
        assert_eq!(outcome.result.items_skipped, Some(1), "{outcome:?}");
    }
}

/// The bytes are compared, and in this moment the user saves the file.
#[test]
fn a_written_file_that_changes_while_it_is_compared_stays() {
    let place = Env::new(100_000);
    let undo = undo_on(&place, &[write("/media/a.nfo", "text")]);
    let user = place.clone();
    let hooked = place.hooked(move |moment| {
        if moment.call == Call::Read && moment.when == When::After {
            user.put_at("/media/a.nfo", "the user's", later());
        }
        Ok(())
    });
    let outcome = run_undo(&hooked, undo);
    let left = place.media.read_text("/a.nfo");
    assert_eq!(left.as_deref(), Some("the user's"), "{outcome:?}");
}

/// Names in `/media` that an undo gave a file it was removing.
pub(crate) fn set_aside(place: &Env) -> Vec<String> {
    let mut names: Vec<_> = tree_of(&*place.roots).into_keys().collect();
    names.retain(|path| path.contains(".fdash-undo-"));
    names
}

/// What the user does to `/media/a.nfo` when the undo of a job that wrote it makes its change `at`.
fn removal_with(
    at: (Call, When),
    does: impl Fn(&Env) + Send + Sync + 'static,
) -> (Env, ExecutionOutcome) {
    let place = Env::new(100_000);
    let undo = undo_on(&place, &[write("/media/a.nfo", "text")]);
    let user = place.clone();
    let hooked = place.hooked(move |moment| {
        if (moment.call, moment.when) == at {
            does(&user);
        }
        Ok(())
    });
    let outcome = run_undo(&hooked, undo);
    (place, outcome)
}

#[test]
fn a_written_file_that_is_saved_right_before_it_goes_has_its_name_again() {
    let (place, outcome) = removal_with((Call::Rename, When::Before), |user| {
        if user.media.exists("/a.nfo") {
            user.put_at("/media/a.nfo", "the user's", later());
        }
    });
    let left = place.media.read_text("/a.nfo");
    assert_eq!(left.as_deref(), Some("the user's"), "{outcome:?}");
    assert_eq!(outcome.result.items_skipped, Some(1));
    assert_eq!(set_aside(&place), Vec::<String>::new());
}

#[test]
fn a_file_that_the_user_makes_while_the_written_one_goes_stays() {
    let (place, outcome) = removal_with((Call::Remove, When::Before), |user| {
        user.put_at("/media/a.nfo", "the user's", later());
    });
    let left = place.media.read_text("/a.nfo");
    assert_eq!(left.as_deref(), Some("the user's"), "{outcome:?}");
    assert_eq!(set_aside(&place), Vec::<String>::new());
}

/// The user saves the file, and then again under its name while it has the other one.
#[test]
fn a_file_whose_name_is_taken_meanwhile_is_kept_and_named() {
    let saved = AtomicBool::new(false);
    let place = Env::new(100_000);
    let undo = undo_on(&place, &[write("/media/a.nfo", "text")]);
    let user = place.clone();
    let hooked = place.hooked(move |moment| {
        let is_first = moment.call == Call::Rename && !saved.load(Ordering::SeqCst);
        if is_first && moment.when == When::Before {
            user.put_at("/media/a.nfo", "first", later());
        } else if is_first {
            saved.store(true, Ordering::SeqCst);
            user.put_at("/media/a.nfo", "second", later());
        }
        Ok(())
    });
    let outcome = run_undo(&hooked, undo);
    let kept = set_aside(&place);
    let name = kept.first().expect("a file under the other name");
    let content = place.media.read_text(name.strip_prefix("/media").unwrap());
    assert_eq!(content.as_deref(), Some("first"));
    let own = place.media.read_text("/a.nfo");
    assert_eq!(own.as_deref(), Some("second"));
    let told = format!("{:?}", outcome.result.warnings);
    assert!(told.contains(name.as_str()), "{told}");
}

/// The worker ends right after the file got its other name, and the next one finds it there.
#[test]
fn a_file_that_a_killed_undo_set_aside_is_settled() {
    // What the user did meanwhile: nothing, a new file of the name, or the file changed under its other name.
    for (does, expected) in [
        ("nothing", vec![]),
        ("new", vec![("/media/a.nfo", "the user's")]),
        ("change", vec![("/media/a.nfo", "changed")]),
    ] {
        let place = Env::new(100_000);
        let undo = undo_on(&place, &[write("/media/a.nfo", "text")]);
        let mut job = KillableJob::of_plan(&place, undo, None);
        let kill = Kill {
            at: 1,
            when: When::After,
        };
        assert!(job.run(Some(kill)).is_none());
        let aside = set_aside(&place).pop().expect("the other name");
        match does {
            "new" => place.put_at("/media/a.nfo", "the user's", later()),
            "change" => place.put_at(&aside, "changed", later()),
            _ => {}
        }
        let outcome = job.run(None).expect("not killed");
        assert_eq!(set_aside(&place), Vec::<String>::new(), "{does}");
        let left = place.media.read_text("/a.nfo");
        let left: Vec<_> = left.iter().map(|text| ("/media/a.nfo", &**text)).collect();
        assert_eq!(left, expected, "{does}: {outcome:?}");
    }
}

/// The undo of a move to another disk, while the user saves the file there right after it was copied back. `and_copy`: they
/// save the copy too.
fn copied_back_while_saved(and_copy: bool) -> (Env, ExecutionOutcome) {
    let place = Env::new(100_000);
    place.put_at("/media/a.txt", "text", OLD);
    let undo = undo_on(&place, &[mv("/media/a.txt", "/backup/a.txt")]);
    let user = place.clone();
    let hooked = place.hooked(move |moment| {
        if (moment.call, moment.when) == (Call::Sync, When::Before) {
            user.put_at("/backup/a.txt", "the user's", later());
            if and_copy {
                user.put_at("/media/a.txt", "also theirs", later());
            }
        }
        Ok(())
    });
    let outcome = run_undo(&hooked, undo);
    (place, outcome)
}

#[test]
fn a_copy_back_goes_when_its_source_changed_and_stays() {
    let (place, outcome) = copied_back_while_saved(false);
    let theirs = place.backup.read_text("/a.txt");
    assert_eq!(theirs.as_deref(), Some("the user's"), "{outcome:?}");
    assert!(!place.media.exists("/a.txt"), "{outcome:?}");
    assert_eq!(outcome.result.items_skipped, Some(1));
}

#[test]
fn a_copy_back_that_the_user_changed_too_stays_and_is_named() {
    let (place, outcome) = copied_back_while_saved(true);
    let copy = place.media.read_text("/a.txt");
    assert_eq!(copy.as_deref(), Some("also theirs"), "{outcome:?}");
    let told = format!("{:?}", outcome.result.warnings);
    assert!(told.contains("/media/a.txt"), "{told}");
}

/// The file at the other disk goes before the undo could remove it: the copy is all there is.
#[test]
fn a_copy_back_whose_source_is_gone_stays_and_is_named() {
    let place = Env::new(100_000);
    place.put_at("/media/a.txt", "text", OLD);
    let undo = undo_on(&place, &[mv("/media/a.txt", "/backup/a.txt")]);
    let user = place.clone();
    let hooked = place.hooked(move |moment| {
        if (moment.call, moment.when) == (Call::Sync, When::Before) {
            user.remove("/backup/a.txt");
        }
        Ok(())
    });
    let outcome = run_undo(&hooked, undo);
    let copy = place.media.read_text("/a.txt");
    assert_eq!(copy.as_deref(), Some("text"), "{outcome:?}");
    let told = format!("{:?}", outcome.result.warnings);
    assert!(told.contains("/media/a.txt"), "{told}");
}

/// The preview knew nothing of it: the user did it while the undo waited, or in the part it did not look at.
#[test]
fn a_folder_with_something_newer_than_its_own_step_stays() {
    let place = Env::new(100_000);
    place.put_at("/media/dir/a.txt", "text", 50_000);
    let operations = [
        rename("/media/dir", "moved"),
        write("/media/moved/a.nfo", "text"),
    ];
    let undo = undo_on(&place, &operations);
    let folder_end = |undo: &mut Plan, own: &[&str], excludes: bool| {
        let end = place.stat("/media/moved").mtime_ms - 1;
        let guards = undo.undo.as_mut().unwrap();
        guards.guards.last_mut().unwrap().until = Some(end);
        guards.own = own
            .iter()
            .map(|path| ItemMark::of(&place.stat(path)))
            .collect();
        guards.own.sort_by_key(|own| own.mtime_ms);
        if excludes {
            *undo = undo.without(&BTreeSet::from([0]));
        }
    };
    // Nobody says that the job made the note and so changed the folder.
    let mut unknown = undo.clone();
    folder_end(&mut unknown, &[], true);
    let outcome = run_undo(&place, unknown);
    assert_eq!(outcome.result.items_skipped, Some(1), "{outcome:?}");
    assert!(place.media.exists("/moved/a.nfo"));
    // The note is the job's, and somebody saved it since.
    let mut changed = undo.clone();
    folder_end(&mut changed, &["/media/moved", "/media/moved/a.nfo"], true);
    let note = place.media.read_text("/moved/a.nfo").unwrap();
    place.put_at("/media/moved/a.nfo", "mine", later());
    let outcome = run_undo(&place, changed);
    assert_eq!(outcome.result.items_skipped, Some(1), "{outcome:?}");
    place.put_at("/media/moved/a.nfo", &note, ENDED);
    let mut own = undo;
    folder_end(&mut own, &["/media/moved", "/media/moved/a.nfo"], true);
    let outcome = run_undo(&place, own);
    assert_eq!(outcome.result.items_skipped, None, "{outcome:?}");
    assert!(place.media.exists("/dir/a.nfo"));
}

/// Before every file of the tests.
pub(crate) const OLD: i64 = 1_600_000_000_000;

/// The undo was about to rename the file back, and its worker ended. Then the user puts an equal one there.
#[test]
fn an_undo_that_only_renames_removes_nothing_for_an_equal_file_at_the_old_place() {
    for is_on_disk in [false, true] {
        let place: Box<dyn Place> = if is_on_disk {
            Box::new(LocalEnv::new())
        } else {
            Box::new(Env::new(100_000))
        };
        place.put_at("/media/a.txt", "text", OLD);
        place.put_folder("media", "/new");
        let undo = undo_on(&*place, &[mv("/media/a.txt", "/media/new/a.txt")]);
        let mut job = KillableJob::of_plan(&*place, undo, None);
        let kill = Kill {
            at: 1,
            when: When::Before,
        };
        assert!(job.run(Some(kill)).is_none());
        place.put_at("/media/a.txt", "text", OLD);
        let both = tree_of(&*place.roots());
        let outcome = job.run(None).expect("not killed");
        assert_eq!(tree_of(&*place.roots()), both, "{outcome:?}");
        assert_eq!(outcome.result.items_skipped, Some(1));
    }
}

/// Windows gives a new folder the creation time of the one that had its name some seconds before, and ext4 its number.
#[test]
fn a_new_folder_of_the_user_with_the_name_of_the_one_the_job_made_stays() {
    let on_disk = LocalEnv::new();
    let undo = undo_on(&on_disk, &[mkdir("/media/Trip")]);
    let folder = on_disk.path("media", "Trip");
    fs::remove_dir(&folder).unwrap();
    // The clock of a disk goes in steps, and nobody does both within one.
    std::thread::sleep(std::time::Duration::from_millis(50));
    fs::create_dir(&folder).unwrap();
    let outcome = run_undo(&on_disk, undo);
    assert!(folder.exists(), "{outcome:?}");

    let in_memory = Env::new(100_000);
    let undo = undo_on(&in_memory, &[mkdir("/media/Trip")]);
    let born = in_memory.stat("/media/Trip").born.unwrap();
    in_memory.remove("/media/Trip");
    in_memory.put_folder("media", "/Trip");
    in_memory.media.repeat_born("/Trip", born.parse().unwrap());
    let outcome = run_undo(&in_memory, undo);
    assert!(in_memory.media.exists("/Trip"), "{outcome:?}");
}

const THEIRS: &str = "file the user's";

/// Runs the undo while the user writes the file `path` right before its change `at`: a new one where nothing is, new
/// contents where a file is. `None` when a folder is there, or when it is the very item that is removed in this moment,
/// which no look can prevent.
fn disturbed(case: &KillCase, at: usize, path: &str) -> Option<(Started, String)> {
    let settings =
        |vfs: InMemoryVfs| vfs.with_capabilities(|root| root.case_sensitive = case.case_sensitive);
    let place = Env::with(100_000, settings, settings);
    let (changes, wrote) = (Arc::new(AtomicUsize::new(0)), Arc::<AtomicBool>::default());
    let (user, written, theirs) = (place.clone(), Arc::clone(&wrote), path.to_owned());
    let left = Arc::clone(&changes);
    let hooked = place.hooked(move |moment| {
        // Counts down from `at` once the undo runs.
        let is_change = moment.call.changes_files() && moment.when == When::Before;
        if !is_change || left.load(Ordering::SeqCst) == 0 {
            return Ok(());
        }
        if left.fetch_sub(1, Ordering::SeqCst) == 1 {
            let is_removed = moment.call == Call::Remove && moment.path.to_string() == theirs;
            let tree = tree_of(&*user.roots);
            let folder = theirs.rsplit_once('/').unwrap().0;
            let has_folder = folder.matches('/').count() < 2 || tree.contains_key(folder);
            let is_folder = tree.get(&theirs).is_some_and(|item| item == "directory");
            if !is_removed && !is_folder && has_folder {
                user.put_at(&theirs, "the user's", later());
                written.store(true, Ordering::SeqCst);
            }
        }
        Ok(())
    });
    let started = Started::run_in(Box::new(hooked), case, None);
    changes.store(at, Ordering::SeqCst);
    let outcome = started.job().run(None).expect("not killed");
    let told = format!("{} at {at}, {path}: {outcome:?}", case.name);
    wrote.load(Ordering::SeqCst).then_some((started, told))
}

#[test]
fn nothing_the_user_does_meanwhile_is_lost() {
    let mut runs = 0;
    for (case, changes) in check_undisturbed(in_memory) {
        let plain = Started::run(in_memory, &case, None);
        let (before, after) = (files(&plain.before), files(&plain.tree()));
        let paths: BTreeSet<_> = before.keys().chain(after.keys()).cloned().collect();
        for at in 1..=changes {
            for path in &paths {
                let Some((started, told)) = disturbed(&case, at, path) else {
                    continue;
                };
                runs += 1;
                let now = started.tree();
                let holds = |content: &str| now.values().any(|item| item == content);
                assert!(holds(THEIRS), "{told}");
                // The user wrote over at most one file.
                let originals: BTreeSet<_> = before.values().collect();
                let lost = originals.iter().filter(|original| !holds(original)).count();
                assert!(lost <= 1, "{told}: {now:?}");
                assert!(!now.keys().any(|path| path.contains(".fdash-")), "{told}");
            }
        }
    }
    assert!(runs > 200, "{runs}");
}

/// A folder may have another case of its name by now.
fn has_theirs(tree: &Tree, path: &str) -> bool {
    let mut items = tree.iter();
    items.any(|(at, item)| at.eq_ignore_ascii_case(path) && item == THEIRS)
}

/// What the user changed between the job and its undo stays as it is, and the rest goes back.
#[test]
fn what_the_user_changed_since_stays() {
    for case in cases() {
        let plain = Started::run(in_memory, &case, None);
        let after = plain.tree();
        for path in files(&after).keys() {
            let started = Started::run(in_memory, &case, None);
            started.place.put_at(path, "the user's", later());
            let outcome = started.job().run(None).expect("not killed");
            let now = started.tree();
            let at = format!("{}: {path}: {outcome:?}", case.name);
            assert!(has_theirs(&now, path), "{at}");
        }
        for path in files(&plain.before).keys() {
            if after.contains_key(path) {
                continue;
            }
            let started = Started::run(in_memory, &case, None);
            started.place.put_at(path, "the user's", later());
            let outcome = started.job().run(None).expect("not killed");
            let now = started.tree();
            let at = format!("{}: new {path}: {outcome:?}", case.name);
            assert!(has_theirs(&now, path), "{at}");
        }
    }
}
