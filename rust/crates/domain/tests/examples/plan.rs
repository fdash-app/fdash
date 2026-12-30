//! Which plans need a confirmation.

use std::collections::BTreeSet;

use fdash_domain::{
    ConflictPolicy, ExpectedFile, FileContent, FileEdit, Operation, Plan, PlanOrigin,
    PluginOperation,
};
use fdash_json::Json;

use crate::support::{copy, delete, mkdir, move_to, path, plan_id, rename};

fn plan(origin: PlanOrigin, operations: Vec<Operation>) -> Plan {
    Plan {
        id: plan_id("p"),
        title: "t".into(),
        origin,
        operations,
        conflict_policy: ConflictPolicy::Ask,
        undo: None,
        shows: None,
    }
}

#[test]
fn requires_confirmation_for_every_plugin_plan() {
    let origin = PlanOrigin::Plugin {
        plugin_id: "x".to_owned(),
    };
    assert!(plan(origin, vec![mkdir("/media/a")]).requires_confirmation());
}

#[test]
fn requires_confirmation_for_core_plans_containing_a_delete_and_only_then() {
    let core = |operation| plan(PlanOrigin::Core, vec![operation]);
    assert!(!core(mkdir("/media/a")).requires_confirmation());
    assert!(core(delete("/media/a")).requires_confirmation());
}

#[test]
fn excluding_the_only_delete_drops_the_confirmation_requirement() {
    let operations = vec![delete("/media/a"), mkdir("/media/b")];
    let trimmed = plan(PlanOrigin::Core, operations).without(&BTreeSet::from([0]));
    assert_eq!(trimmed.operations, [mkdir("/media/b")]);
    assert!(!trimmed.requires_confirmation());
}

fn edit(links: Option<u64>) -> Operation {
    let expected = ExpectedFile {
        size: 0,
        mtime_ms: 0,
        parts: Vec::new(),
    };
    let content = FileContent::new(Vec::new());
    let mut edit = FileEdit::new(
        path("/media/a"),
        expected,
        Vec::new(),
        content,
        Vec::new(),
        false,
    );
    edit.links = links;
    Operation::EditFile(Box::new(edit))
}

/// What a plan may do without its preview, by its conflict policy.
fn skips(operations: &[Operation]) -> Vec<ConflictPolicy> {
    let origin = PlanOrigin::Plugin {
        plugin_id: "x".to_owned(),
    };
    let policies = ConflictPolicy::ALL.iter().copied();
    policies
        .filter(|policy| {
            let plan = Plan {
                conflict_policy: *policy,
                ..plan(origin.clone(), operations.to_vec())
            };
            plan.may_skip_preview()
        })
        .collect()
}

#[test]
fn no_policy_lets_a_plan_with_a_delete_run_without_the_preview() {
    assert_eq!(skips(&[delete("/media/a")]), []);
    assert_eq!(skips(&[mkdir("/media/b"), delete("/media/a")]), []);
}

#[test]
fn a_plan_that_replaces_files_without_a_question_needs_the_preview() {
    use ConflictPolicy::{Ask, Rename, Skip};
    let write = Operation::WriteFile {
        path: path("/media/a"),
        content: FileContent::new(Vec::new()),
    };
    let run = Operation::Plugin(PluginOperation {
        plugin_id: "x".to_owned(),
        operation_id: "pack".to_owned(),
        input: Json::Null,
        inputs: Vec::new(),
        declared_outputs: vec![path("/media/a.zip")],
    });
    let (copy, moved) = (
        copy("/media/a", "/media/b"),
        move_to("/media/a", "/media/b"),
    );
    for operation in [copy, moved, rename("/media/a", "b"), write, run] {
        assert_eq!(skips(&[mkdir("/media/c"), operation]), [Ask, Skip, Rename]);
    }
}

#[test]
fn a_plan_of_folders_and_edits_needs_the_preview_only_for_a_file_with_several_names() {
    let all = ConflictPolicy::ALL;
    assert_eq!(skips(&[mkdir("/media/a"), edit(Some(1)), edit(None)]), all);
    assert_eq!(skips(&[edit(Some(1)), edit(Some(2))]), []);
}
