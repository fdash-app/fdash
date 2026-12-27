//! On Windows, the source of a move to another disk is open in a program that lets nobody remove it.

use std::fs::{self, File};
use std::io::Write as _;
use std::os::windows::fs::OpenOptionsExt as _;
use std::path::Path;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use fdash_adapters::system::SystemClock;
use fdash_domain::ConflictPolicy;
use fdash_job_runtime::executor::ExecutionStatus;

use crate::support::{Call, HookedRoots, LocalEnv, Place as _, RunOptions, When, mv, run_on};

/// `FILE_SHARE_READ | FILE_SHARE_WRITE`: others may read and write, but not remove.
const NOT_REMOVABLE: u32 = 3;
/// Shorter than all tries of a replacing rename, and so long that a slow machine does not matter.
const LATE: Duration = Duration::from_millis(1000);

fn hold(path: &Path) -> File {
    let mut options = File::options();
    options.read(true).write(true).share_mode(NOT_REMOVABLE);
    options.open(path).unwrap()
}

/// The program saves after the last look at the source, right before its removal, and closes the file later.
#[test]
fn what_is_saved_after_the_last_look_at_a_moved_file_stays() {
    for verify_checksum in [false, true] {
        let env = LocalEnv::apart();
        let source = env.path("media", "app.log");
        fs::write(&source, "old log").unwrap();
        let program = Mutex::new(Some(hold(&source)));
        let roots = HookedRoots::new(env.roots(), move |moment| {
            if moment.call == Call::Remove
                && moment.when == When::Before
                && moment.path.to_string() == "/media/app.log"
                && let Some(mut file) = program.lock().unwrap().take()
            {
                file.write_all(b"my work").unwrap();
                thread::spawn(move || {
                    thread::sleep(LATE);
                    drop(file);
                });
            }
            Ok(())
        });
        let options = RunOptions {
            policy: ConflictPolicy::Overwrite,
            verify_checksum,
            ..RunOptions::default()
        };
        let plan = vec![mv("/media/app.log", "/backup/app.log")];
        let run = run_on(&roots.apart(), &SystemClock, plan, options);
        let kept = fs::read_to_string(&source).ok();
        assert_eq!(kept.as_deref(), Some("my work"), "{verify_checksum}");
        assert!(matches!(run.outcome.status, ExecutionStatus::Failed(_)));
    }
}

/// Every source of the group is tried, so a wait for each would add up to more than a minute.
#[test]
fn a_move_of_many_held_files_does_not_wait_for_each() {
    let env = LocalEnv::apart();
    let names: Vec<_> = (0..60).map(|number| format!("f{number}")).collect();
    let held: Vec<_> = names
        .iter()
        .map(|name| {
            let file = env.path("media", name);
            fs::write(&file, "x").unwrap();
            hold(&file)
        })
        .collect();
    let plan = names
        .iter()
        .map(|name| mv(&format!("/media/{name}"), &format!("/backup/{name}")))
        .collect();
    let start = Instant::now();
    let roots = HookedRoots::new(env.roots(), |_| Ok(())).apart();
    let run = run_on(&roots, &SystemClock, plan, RunOptions::default());
    assert!(matches!(run.outcome.status, ExecutionStatus::Failed(_)));
    assert!(
        start.elapsed() < Duration::from_secs(30),
        "{:?}",
        start.elapsed()
    );
    drop(held);
}

/// A job ends with the first target that stays held, so only that one takes the time of all tries.
#[test]
fn a_job_over_many_held_targets_waits_for_the_first_alone() {
    let env = LocalEnv::apart();
    let mut held = Vec::new();
    let mut plan = Vec::new();
    for number in 0..20 {
        let name = format!("f{number}");
        fs::write(env.path("media", &name), "new").unwrap();
        fs::write(env.path("backup", &name), "old").unwrap();
        held.push(hold(&env.path("backup", &name)));
        plan.push(mv(&format!("/media/{name}"), &format!("/backup/{name}")));
    }
    let renames = std::sync::Arc::new(Mutex::new(0));
    let counted = std::sync::Arc::clone(&renames);
    let roots = HookedRoots::new(env.roots(), move |moment| {
        if moment.call == Call::Rename {
            *counted.lock().unwrap() += 1;
        }
        Ok(())
    });
    let options = RunOptions {
        policy: ConflictPolicy::Overwrite,
        ..RunOptions::default()
    };
    let run = run_on(&roots.apart(), &SystemClock, plan, options);
    assert!(matches!(run.outcome.status, ExecutionStatus::Failed(_)));
    assert_eq!(*renames.lock().unwrap(), 1);
}
