//! A copy pasted into the folder of its source: a free name beside it.

use std::sync::Arc;

use fdash_application::testing::{InMemoryVfs, TestCore, test_path};
use fdash_application::use_cases::PlanRequest;
use fdash_domain::{
    ClipboardMode, ConflictPolicy, DomainError, DomainErrorCode, Job, Operation, Plan, TransferKind,
};

use super::drafts::create;
use super::support::{Setup, code, root};

/// `media` with files and folders to copy, `windows` that ignores case, and the read-only `archive`.
fn roots(core: &TestCore) -> Vec<Arc<InMemoryVfs>> {
    let media = root(core, "/media").with_page_size(2);
    media
        .seed_file("/docs/a.txt", "a")
        .seed_file("/docs/b.txt", "b")
        .seed_file("/docs/b - Copy.txt", "b")
        .seed_dir("/docs/v1.2")
        .seed_file("/other/c.txt", "c");
    let windows = root(core, "/windows").with_capabilities(|can| can.case_sensitive = false);
    windows
        .seed_file("/A.txt", "A")
        .seed_file("/a - copy.TXT", "A");
    let archive = root(core, "/archive").with_capabilities(|can| can.writable = false);
    archive.seed_file("/r.txt", "r");
    [media, windows, archive].map(Arc::new).into()
}

fn paste_plan(test: &Setup, sources: &[&str], target: &str) -> Result<Plan, DomainError> {
    let id = create(test, ClipboardMode::Copy, sources)?.id;
    let (paste, target) = (&test.use_cases.paste_draft, test_path(target));
    let pasted = paste.execute(&test.owner, &id, &target, ConflictPolicy::Ask);
    test.run(pasted).map(|view| planned(view.job))
}

fn planned(job: Job) -> Plan {
    job.plan.unwrap().as_ref().clone()
}

fn targets(plan: &Plan) -> Vec<String> {
    let targets = plan
        .operations
        .iter()
        .filter_map(|operation| match operation {
            Operation::Copy { to, .. } | Operation::Move { to, .. } => Some(to.to_string()),
            _ => None,
        });
    targets.collect()
}

#[test]
fn takes_the_first_free_name_of_a_file_and_of_a_folder_with_a_dot() {
    let test = Setup::new(roots);
    let sources = ["/media/docs/a.txt", "/media/docs/b.txt", "/media/docs/v1.2"];
    let plan = paste_plan(&test, &sources, "/media/docs").unwrap();
    let expected = [
        "/media/docs/a - Copy.txt",
        "/media/docs/b - Copy (2).txt",
        "/media/docs/v1.2 - Copy",
    ];
    assert_eq!(targets(&plan), expected);
}

#[test]
fn leaves_the_sources_from_elsewhere_as_they_are() {
    let test = Setup::new(roots);
    let sources = ["/media/docs/a.txt", "/media/other/c.txt"];
    let plan = paste_plan(&test, &sources, "/media/docs").unwrap();
    let expected = ["/media/docs/a - Copy.txt", "/media/docs/c.txt"];
    assert_eq!(targets(&plan), expected);
}

#[test]
fn counts_the_names_of_a_root_that_ignores_case_and_those_it_has_given() {
    let test = Setup::new(roots);
    let plan = paste_plan(&test, &["/windows/A.txt"], "/windows").unwrap();
    assert_eq!(targets(&plan), ["/windows/A - Copy (2).txt"]);
    // A plan request may name one source twice.
    let twice = transfer(&test, TransferKind::Copy, &["/media/docs/a.txt"; 2], true).unwrap();
    let expected = ["/media/docs/a - Copy.txt", "/media/docs/a - Copy (2).txt"];
    assert_eq!(targets(&twice), expected);
}

fn transfer(
    test: &Setup,
    kind: TransferKind,
    sources: &[&str],
    copies_beside_sources: bool,
) -> Result<Plan, DomainError> {
    let request = PlanRequest::Transfer {
        kind,
        sources: sources.iter().map(|path| test_path(path)).collect(),
        target_dir: test_path("/media/docs"),
        conflict_policy: ConflictPolicy::Ask,
        copies_beside_sources,
    };
    let prepared = test.run(test.use_cases.prepare_plan.execute(&test.owner, request));
    prepared.map(|stored| stored.plan.as_ref().clone())
}

#[test]
fn starts_a_copy_draft_beside_its_source_too() {
    let test = Setup::new(roots);
    let id = create(&test, ClipboardMode::Copy, &["/media/docs/a.txt"])
        .unwrap()
        .id;
    let (start, target) = (&test.use_cases.start_draft, test_path("/media/docs"));
    let started = start.execute(&test.owner, &id, &target, None);
    let plan = planned(test.run(started).unwrap().job);
    assert_eq!(targets(&plan), ["/media/docs/a - Copy.txt"]);
}

#[test]
fn refuses_a_cut_a_copy_dialog_an_item_that_is_gone_and_a_read_only_folder() {
    let test = Setup::new(roots);
    let refused = DomainErrorCode::ValidationError;
    let cut = create(&test, ClipboardMode::Cut, &["/media/docs/a.txt"])
        .unwrap()
        .id;
    let (paste, target) = (&test.use_cases.paste_draft, test_path("/media/docs"));
    let pasted = paste.execute(&test.owner, &cut, &target, ConflictPolicy::Ask);
    assert_eq!(code(test.run(pasted)), refused);
    let one = ["/media/docs/a.txt"];
    assert_eq!(
        code(transfer(&test, TransferKind::Copy, &one, false)),
        refused
    );
    assert_eq!(
        code(transfer(&test, TransferKind::Move, &one, true)),
        refused
    );
    let gone = ["/media/docs/gone.txt"];
    assert_eq!(
        code(transfer(&test, TransferKind::Copy, &gone, true)),
        refused
    );
    let read_only = paste_plan(&test, &["/archive/r.txt"], "/archive");
    assert_eq!(code(read_only), DomainErrorCode::ValidationError);
}
