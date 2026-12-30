//! Plans of a plugin's command that run without the preview (ADR-0061, 4), and those that are previewed all the same.

use std::sync::Arc;

use async_trait::async_trait;
use fdash_application::CoreEvent;
use fdash_application::plugins::{
    ManifestCommand, PluginAction, PluginAdmin as _, PluginChanges, PluginCommandPlacement,
    PluginPlanDraft,
};
use fdash_application::ports::{
    AccessAction, AccessPolicy, AccessResource, JobRepository as _, PlanStore as _,
    PluginGuestAnswer,
};
use fdash_application::testing::{FixedAccessPolicy, TestCore, test_manifest, test_path as p};
use fdash_application::use_cases::PluginCommandOutcome;
use fdash_domain::{
    ConflictPolicy, DomainError, DomainErrorCode, Job, JobKind, JobLabel, JobStatus, Operation,
    PlanChoices, PlanId, PlanOrigin, UserIdentity,
};

use super::plugin_commands::{COMMAND, retag};
use super::plugin_core::{PluginCore, builtin, code, guest};

/// The plugin `checksum`, whose manifest has `changes` and whose command answers a direct plan of `operations`.
fn plugin(
    changes: PluginChanges,
    policy: ConflictPolicy,
    operations: Vec<Operation>,
) -> PluginCore {
    plugin_with(None, changes, policy, operations)
}

fn plugin_with(
    access: Option<Arc<dyn AccessPolicy>>,
    changes: PluginChanges,
    policy: ConflictPolicy,
    operations: Vec<Operation>,
) -> PluginCore {
    let mut manifest = test_manifest("checksum");
    manifest.permissions.changes = changes;
    manifest.contributes.commands = vec![ManifestCommand {
        id: COMMAND.to_owned(),
        title: "SHA-256".into(),
        short_title: None,
        placements: vec![PluginCommandPlacement::Palette],
        when: None,
        keys: Vec::new(),
        icon: None,
        variants: Vec::new(),
        category: None,
        page: None,
    }];
    let core = TestCore::new(FixedAccessPolicy::allow());
    let test = PluginCore::with(core, [builtin(manifest)], |deps| {
        deps.access = access.unwrap_or_else(|| deps.access.clone());
    });
    let action = PluginAction::SubmitPlan(PluginPlanDraft {
        title: "Save".into(),
        operations,
        conflict_policy: policy,
        is_direct: true,
        shows: None,
    });
    test.answer_with(move |_, _| Ok(PluginGuestAnswer::InvokeCommand(action.clone())));
    test
}

fn make_folder() -> Vec<Operation> {
    vec![Operation::Mkdir {
        path: p("/media/new"),
    }]
}

fn copy_over() -> Vec<Operation> {
    let (from, to) = (p("/media/docs/a.txt"), p("/media/docs/b.txt"));
    vec![Operation::Copy { from, to }]
}

/// The job that ran the plan at once.
fn started(test: &PluginCore) -> Job {
    match test.invoke(COMMAND) {
        Ok(PluginCommandOutcome::Task(job)) => job.job,
        other => panic!("not started: {other:?}"),
    }
}

/// The plan waits for its preview, and nothing runs.
fn is_previewed(test: &PluginCore) {
    let before = test.core.scheduler.submitted.all().len();
    let Ok(PluginCommandOutcome::Plan(stored)) = test.invoke(COMMAND) else {
        panic!("not previewed");
    };
    assert_eq!(test.core.scheduler.submitted.all().len(), before);
    let found = test.run(test.core.plans.get(&stored.plan.id, &test.owner.id));
    assert_eq!(found, Ok(stored));
}

#[test]
fn a_direct_plan_of_a_plugin_that_may_runs_at_once_as_an_ordinary_job() {
    let test = plugin(PluginChanges::Direct, ConflictPolicy::Ask, make_folder());
    let job = started(&test);
    assert_eq!(
        test.core.scheduler.submitted.all(),
        std::slice::from_ref(&job)
    );
    assert_eq!((job.kind, job.status), (JobKind::Plan, JobStatus::Queued));
    assert_eq!(job.owner_id, test.owner.id);
    let label = JobLabel::Plugin {
        plugin_id: "checksum".to_owned(),
        command_id: Some(COMMAND.to_owned()),
        title: "Save".into(),
        items: None,
    };
    assert_eq!(job.label, label);
    let plan = job.plan.as_deref().unwrap();
    let plugin_id = "checksum".to_owned();
    assert_eq!(plan.origin, PlanOrigin::Plugin { plugin_id });
    assert_eq!(plan.operations, make_folder());
    assert_eq!(plan.conflict_policy, ConflictPolicy::Ask);
    assert!(plan.requires_confirmation(), "no client may leave it out");
}

#[test]
fn a_plugin_that_may_not_is_previewed_and_hears_of_no_error() {
    let policy = ConflictPolicy::Ask;
    is_previewed(&plugin(PluginChanges::Preview, policy, make_folder()));
}

#[test]
fn a_plan_that_does_not_ask_for_it_is_previewed() {
    let test = plugin(PluginChanges::Direct, ConflictPolicy::Ask, make_folder());
    test.answer_with(|_, _| {
        let plan = PluginPlanDraft {
            title: "Save".into(),
            operations: make_folder(),
            conflict_policy: ConflictPolicy::Ask,
            is_direct: false,
            shows: None,
        };
        let action = PluginAction::SubmitPlan(plan);
        Ok(PluginGuestAnswer::InvokeCommand(action))
    });
    is_previewed(&test);
}

#[test]
fn the_owner_takes_it_back_and_gives_it_again() {
    let test = plugin(PluginChanges::Direct, ConflictPolicy::Ask, make_folder());
    let switch = &test.use_cases.set_plugin_changes;
    let set = |changes| test.run(switch.execute(&test.owner, "checksum", changes));
    assert!(set(PluginChanges::Preview).unwrap().previews_all);
    is_previewed(&test);
    assert!(!set(PluginChanges::Direct).unwrap().previews_all);
    started(&test);
    let events = test.core.events.events.all();
    let announced = events
        .iter()
        .filter(|event| matches!(event, CoreEvent::PluginsChanged));
    assert_eq!(announced.count(), 2);
}

#[test]
fn a_permission_taken_back_while_the_command_runs_holds_for_its_plan() {
    let test = plugin(PluginChanges::Direct, ConflictPolicy::Ask, make_folder());
    let plugins = Arc::clone(&test.plugins);
    test.answer_with(move |_, _| {
        let preview = plugins.set_changes("checksum", PluginChanges::Preview);
        fdash_application::testing::run(preview).unwrap();
        let plan = PluginPlanDraft {
            title: "Save".into(),
            operations: make_folder(),
            conflict_policy: ConflictPolicy::Ask,
            is_direct: true,
            shows: None,
        };
        let action = PluginAction::SubmitPlan(plan);
        Ok(PluginGuestAnswer::InvokeCommand(action))
    });
    is_previewed(&test);
}

#[test]
fn a_plan_that_deletes_is_previewed() {
    let delete = Operation::Delete {
        path: p("/media/docs/a.txt"),
    };
    let operations = [make_folder(), vec![delete]].concat();
    let test = plugin(PluginChanges::Direct, ConflictPolicy::Ask, operations);
    is_previewed(&test);
}

#[test]
fn a_plan_that_overwrites_unasked_is_previewed_also_while_nothing_is_there() {
    for policy in [ConflictPolicy::Overwrite, ConflictPolicy::OverwriteIfNewer] {
        is_previewed(&plugin(PluginChanges::Direct, policy, copy_over()));
    }
    for policy in [
        ConflictPolicy::Ask,
        ConflictPolicy::Skip,
        ConflictPolicy::Rename,
    ] {
        let job = started(&plugin(PluginChanges::Direct, policy, copy_over()));
        // The job asks, skips or renames as it does after a preview.
        assert_eq!(job.plan.unwrap().conflict_policy, policy);
    }
}

#[test]
fn an_edit_is_previewed_when_its_file_has_several_names() {
    let edit = || vec![retag("/media/docs/a.txt")];
    let test = plugin(PluginChanges::Direct, ConflictPolicy::Ask, edit());
    let job = started(&test);
    let plan = job.plan.unwrap();
    let edits: Vec<_> = plan.edits().map(|(_, edit)| edit.links).collect();
    assert_eq!(edits, [Some(1)]);
    // Should it get another name before the job comes to it, the job leaves it out.
    assert!(plan.edits().all(|(_, edit)| edit.is_left_out(Some(2))));

    test.core.media.set_links("/docs/a.txt", 2);
    is_previewed(&test);
}

#[test]
fn an_invalid_direct_plan_is_refused_like_any_other() {
    let nowhere = vec![Operation::Mkdir {
        path: p("/nowhere/x"),
    }];
    let test = plugin(PluginChanges::Direct, ConflictPolicy::Ask, nowhere);
    assert_eq!(code(&test.invoke(COMMAND)), Some(DomainErrorCode::NotFound));
    let empty = plugin(PluginChanges::Direct, ConflictPolicy::Ask, Vec::new());
    let refused = code(&empty.invoke(COMMAND));
    assert_eq!(refused, Some(DomainErrorCode::ValidationError));
    assert!(test.core.scheduler.submitted.is_empty());
    assert!(empty.core.scheduler.submitted.is_empty());
}

/// Allows everything but one thing.
#[derive(Debug)]
struct Without(fn(AccessAction, &AccessResource) -> bool);

#[async_trait]
impl AccessPolicy for Without {
    async fn check(
        &self,
        _: &UserIdentity,
        action: AccessAction,
        resource: AccessResource,
    ) -> Result<(), DomainError> {
        let refused = || DomainError::new(DomainErrorCode::PermissionDenied, "Not yours");
        (!(self.0)(action, &resource))
            .then_some(())
            .ok_or_else(refused)
    }
}

#[test]
fn a_direct_plan_needs_every_right_that_a_confirmed_one_needs() {
    let no_path = |action: AccessAction, resource: &AccessResource| {
        action == AccessAction::Write && *resource == AccessResource::Path(p("/media/new"))
    };
    let no_plans = |action: AccessAction, resource: &AccessResource| {
        action == AccessAction::Control && matches!(resource, AccessResource::Plan { .. })
    };
    for policy in [Without(no_path), Without(no_plans)] {
        let operations = make_folder();
        let test = plugin_with(
            Some(Arc::new(policy)),
            PluginChanges::Direct,
            ConflictPolicy::Ask,
            operations,
        );
        // Without the selection, which the user may not read either.
        let invoke = &test.use_cases.invoke_plugin_command;
        let context = fdash_application::plugins::PluginCommandContext::default();
        let owner = (&test.owner).into();
        let refused = test.run(invoke.execute(&owner, "checksum", COMMAND, context));
        assert_eq!(code(&refused), Some(DomainErrorCode::PermissionDenied));
        assert!(test.core.scheduler.submitted.is_empty());
    }
}

#[test]
fn a_client_gets_at_no_direct_plan() {
    let test = plugin(PluginChanges::Direct, ConflictPolicy::Ask, make_folder());
    let job = started(&test);
    let id = PlanId::parse(job.id.as_str()).unwrap();
    let get = |user| test.run(test.use_cases.get_plan.execute(user, &id));
    assert_eq!(code(&get(&test.owner)), Some(DomainErrorCode::PlanExpired));
    let submit = |user: &UserIdentity, choices| {
        let submit = &test.use_cases.submit_plan;
        test.run(submit.execute(user, &id, &choices))
    };
    // The same again is the same job, as after a preview; anything else is refused.
    let again = submit(&test.owner, PlanChoices::default()).unwrap();
    assert_eq!(again.job, job);
    let other = PlanChoices {
        excluded: [0].into(),
        ..PlanChoices::default()
    };
    let changed = submit(&test.owner, other);
    assert_eq!(code(&changed), Some(DomainErrorCode::Conflict));
    let stranger = submit(&guest(), PlanChoices::default());
    assert_eq!(code(&stranger), Some(DomainErrorCode::PlanExpired));
    assert_eq!(test.core.scheduler.submitted.all().len(), 1);
    assert_eq!(test.run(test.core.jobs.get(&job.id)), Ok(job));
}
