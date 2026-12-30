//! What is kept of a file that is being changed: that nothing typed is lost, and to whom it belongs.

use std::sync::Arc;

use fdash_application::changed_files::{ChangedFiles, ChangedFilesDeps};
use fdash_application::plugins::{ManifestViewer, PluginChanges, PluginFileAccess};
use fdash_application::ports::{
    ChangedFile, ChangedFileStore as _, ExitStatus, JobRepository, JobScheduler, KeptStep,
    WorkerEvent, WorkerExitReason, WorkerResult,
};
use fdash_application::testing::{FixedAccessPolicy, TestCore, test_manifest, test_path};
use fdash_application::use_cases::{
    KeptChangedFiles, MoreSteps, NewChanges, SaveOutcome, SaveRequest, UseCaseDeps,
};
use fdash_application::{ChangedFileChange, ChangedFileEnd, CoreEvent, NotSavedReason};
use fdash_domain::{
    ChangedFileId, DomainError, DomainErrorCode, EditPiece, FileEdit, Job, JobId, JobStep,
    JobStepStatus, Operation, StepRef, UserIdentity,
};
use fdash_encodings::TextEncoding;
use fdash_file_changes::{Changes, Step, StepKind, sha256};

use super::plugin_core::{PluginCore, builtin, code, guest};
use super::support::detail;

pub(crate) const PLUGIN: &str = "editor";
/// The file `/docs/a.txt` of the root `media`, with the text `abc`.
pub(crate) const FILE: &str = "/media/docs/a.txt";
pub(crate) const IN_ROOT: &str = "/docs/a.txt";
pub(crate) const VIEW: &str = "tab-1";

/// The step `number` that types `came` at a place.
pub(crate) fn typed(number: u64, at: u64, came: &str) -> Step {
    Step {
        number,
        at,
        went: 0,
        came: came.as_bytes().to_vec(),
        kind: StepKind::Typed,
        group: number,
    }
}

/// The file as an editor changes it, with the use cases on the real coordinator and workers played by the test.
pub(crate) struct Editing {
    pub(crate) test: PluginCore,
    pub(crate) files: ChangedFiles,
}

impl Editing {
    pub(crate) fn new() -> Self {
        Self::with(PluginChanges::Direct, |core| core.coordinator.clone())
    }

    /// With a scheduler that never runs a job, as if the core had been killed right after it took one.
    pub(crate) fn never_run() -> Self {
        Self::with(PluginChanges::Direct, |core| core.scheduler.clone())
    }

    pub(crate) fn with(
        changes: PluginChanges,
        scheduler: impl FnOnce(&TestCore) -> Arc<dyn JobScheduler>,
    ) -> Self {
        Self::with_deps(changes, scheduler, |_| ())
    }

    /// `change` gives the use cases something else than usual.
    pub(crate) fn with_deps(
        changes: PluginChanges,
        scheduler: impl FnOnce(&TestCore) -> Arc<dyn JobScheduler>,
        change: impl FnOnce(&mut UseCaseDeps),
    ) -> Self {
        let core = TestCore::new(FixedAccessPolicy::allow());
        core.media.edit_file(IN_ROOT, "abc");
        let scheduler = scheduler(&core);
        let mut manifest = test_manifest(PLUGIN);
        manifest.permissions.fs = PluginFileAccess::Read;
        manifest.permissions.changes = changes;
        manifest.contributes.viewers = vec![ManifestViewer {
            id: format!("{PLUGIN}.edit"),
            title: "Edit".into(),
            page: Some("ui/index.html".to_owned()),
            screen: None,
            reads: None,
            file_types: Vec::new(),
            extensions: vec![".txt".to_owned()],
            mime_types: Vec::new(),
            mobile: Some(true),
            shortcuts: Vec::new(),
        }];
        let store = core.changed_files.clone();
        let mut files = None;
        let test = PluginCore::with(core, [builtin(manifest)], |deps| {
            let service = ChangedFiles::new(ChangedFilesDeps {
                store,
                jobs: deps.jobs.clone(),
                scheduler: scheduler.clone(),
                plans: deps.plans.clone(),
                resolver: deps.resolver.clone(),
                events: deps.events.clone(),
                clock: deps.clock.clone(),
                tasks: deps.tasks.clone(),
                logger: deps.logger.clone(),
                // They expire a moment after a view showed them last.
                keep_ms: 0,
            });
            deps.scheduler = scheduler.clone();
            deps.changed_files = service.clone();
            files = Some(service);
            change(deps);
        });
        let files = files.unwrap();
        let listener = files.clone();
        let listener = Arc::new(move |job: &Job| listener.job_ended(job));
        test.core.coordinator.on_job_ended(listener);
        Self { test, files }
    }

    /// A view begins to change [`FILE`], which has the text `abc`.
    pub(crate) fn keep(&self, steps: Vec<impl Into<KeptStep>>) -> ChangedFile {
        self.try_keep(new(steps)).unwrap()
    }

    pub(crate) fn try_keep(&self, new: NewChanges) -> Result<ChangedFile, DomainError> {
        let keep = &self.test.use_cases.keep_changed_file;
        self.test.run(keep.execute(&self.test.owner, new))
    }

    pub(crate) fn add(
        &self,
        file: &ChangedFile,
        steps: Vec<impl Into<KeptStep>>,
    ) -> Result<u64, DomainError> {
        let more = MoreSteps {
            claim: file.claim.id.clone(),
            steps: kept_steps(steps),
        };
        let add = &self.test.use_cases.add_changed_steps;
        self.test.run(add.execute(&self.test.owner, &file.id, more))
    }

    pub(crate) fn save(&self, file: &ChangedFile, up_to: u64) -> Result<SaveOutcome, DomainError> {
        self.save_as(file, up_to, None)
    }

    /// A save by a view that says which text it shows.
    pub(crate) fn save_shown(
        &self,
        file: &ChangedFile,
        up_to: u64,
        shown: &str,
    ) -> Result<SaveOutcome, DomainError> {
        self.save_as(file, up_to, Some(sha256(shown.as_bytes())))
    }

    fn save_as(
        &self,
        file: &ChangedFile,
        up_to: u64,
        shown: Option<[u8; 32]>,
    ) -> Result<SaveOutcome, DomainError> {
        let request = SaveRequest {
            claim: file.claim.id.clone(),
            up_to,
            plugin_id: PLUGIN.to_owned(),
            is_direct: true,
            shown,
        };
        let save = &self.test.use_cases.save_changed_file;
        self.test
            .run(save.execute(&self.test.owner, &file.id, request))
    }

    /// The save became a job; its id.
    pub(crate) fn save_job(&self, file: &ChangedFile, up_to: u64) -> JobId {
        match self.save(file, up_to) {
            Ok(SaveOutcome::Job(view)) => view.job.id.clone(),
            other => panic!("no job: {other:?}"),
        }
    }

    /// The worker of the job does what the plan says and tells it.
    pub(crate) fn work(&self, job: &JobId) {
        self.write(job);
        self.end(job, JobStepStatus::Done, None);
    }

    /// The worker writes the file and tells nobody.
    pub(crate) fn write(&self, job: &JobId) {
        let stored = self.test.run(self.jobs().get(job)).unwrap();
        let plan = stored.plan.unwrap();
        let media = &self.test.core.media;
        match plan.operations.as_slice() {
            [Operation::EditFile(edit)] => {
                let old = media.read_text(IN_ROOT).unwrap();
                media.edit_file(IN_ROOT, edited(old.as_bytes(), edit));
            }
            [Operation::WriteFile { content, .. }] => {
                media.seed_file(IN_ROOT, content.as_bytes().to_vec());
            }
            other => panic!("no save writes with {other:?}"),
        }
    }

    /// The job ends as succeeded, whatever became of its step.
    pub(crate) fn end(&self, job: &JobId, status: JobStepStatus, code: Option<DomainErrorCode>) {
        let worker = self.test.core.workers.worker_for(job).unwrap();
        worker.emit(WorkerEvent::StepsDone(vec![step(status, code)]));
        worker.emit(WorkerEvent::Result(WorkerResult::Succeeded {
            result: None,
            plugin_output: None,
        }));
        worker.exit(WorkerExitReason::Completed, ExitStatus::Code(0));
        self.test.core.tasks.settle();
    }

    pub(crate) fn jobs(&self) -> &dyn JobRepository {
        &*self.test.core.jobs
    }

    pub(crate) fn kept(&self, file: &ChangedFile) -> Option<ChangedFile> {
        self.test
            .run(self.test.core.changed_files.find(&file.id))
            .unwrap()
    }

    /// The text that a view gets that goes on with the file.
    pub(crate) fn text(&self, file: &ChangedFile) -> String {
        String::from_utf8(self.read(file).0).unwrap()
    }

    /// Its bytes, and the encoding that they have.
    pub(crate) fn read(&self, file: &ChangedFile) -> (Vec<u8>, TextEncoding) {
        let (test, owner) = (&self.test, &self.test.owner);
        let content = test.run(test.use_cases.get_changed_file.execute(owner, &file.id));
        let content = content.unwrap();
        let original = &test.use_cases.read_changed_original;
        let (original, bytes) = test.run(original.execute(owner, &file.id)).unwrap();
        assert_eq!(original, content.file.original);
        assert_eq!(sha256(&bytes), original.sha256);
        let mut changes = Changes::new(bytes, original.step);
        let mut encoding = content.file.encoding;
        for kept in content.steps {
            encoding = kept.encoding.unwrap_or(encoding);
            changes.apply(kept.step).unwrap();
        }
        assert_eq!(changes.last_number(), content.file.last_step);
        assert_eq!(changes.len(), content.file.size);
        (changes.bytes(), encoding)
    }

    pub(crate) fn on_disk(&self) -> Option<String> {
        self.test.core.media.read_text(IN_ROOT)
    }

    /// What the views were told since the last time.
    pub(crate) fn told(&self) -> Vec<ChangedFileChange> {
        let events = self.test.core.events.events.take().into_iter();
        let told = events.filter_map(|event| match event {
            CoreEvent::ChangedFile(change) => Some(*change),
            _ => None,
        });
        told.collect()
    }

    /// Why saves were given up since the last time.
    pub(crate) fn not_saved(&self) -> Vec<NotSavedReason> {
        let told = self.told().into_iter();
        told.filter_map(|change| change.not_saved)
            .map(|not| not.reason)
            .collect()
    }
}

fn edited(old: &[u8], edit: &FileEdit) -> Vec<u8> {
    let mut content = edit.content.as_bytes().iter().copied();
    let mut made = Vec::new();
    for piece in &edit.pieces {
        match piece {
            EditPiece::Old { offset, length } => {
                let from = usize::try_from(*offset).unwrap();
                made.extend_from_slice(
                    old.get(from..from + usize::try_from(*length).unwrap())
                        .unwrap(),
                );
            }
            EditPiece::New { length } => {
                made.extend(content.by_ref().take(usize::try_from(*length).unwrap()));
            }
            other => panic!("no save has {other:?}"),
        }
    }
    made
}

fn step(status: JobStepStatus, error_code: Option<DomainErrorCode>) -> JobStep {
    JobStep {
        seq: 1,
        operation_index: 0,
        step_ref: StepRef::new(0, &[]),
        source: None,
        target: Some(test_path(FILE)),
        status,
        bytes: 0,
        error_code,
        ending: None,
        made: None,
        ended_at: None,
    }
}

fn kept_steps(steps: Vec<impl Into<KeptStep>>) -> Vec<KeptStep> {
    steps.into_iter().map(Into::into).collect()
}

/// What a view asks that opened [`FILE`] with the text `abc`.
pub(crate) fn new(steps: Vec<impl Into<KeptStep>>) -> NewChanges {
    NewChanges {
        path: test_path(FILE),
        plugin_id: PLUGIN.to_owned(),
        view: VIEW.to_owned(),
        original: sha256(b"abc"),
        encoding: TextEncoding::Utf8,
        steps: kept_steps(steps),
        replaces: None,
    }
}

/// The reason that a page reads in a refusal.
pub(crate) fn reason<T: std::fmt::Debug>(result: Result<T, DomainError>) -> String {
    let error = result.unwrap_err();
    detail(&error, "reason").trim_matches('"').to_owned()
}

#[test]
fn keeps_a_file_with_its_original_and_its_steps() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d"), typed(2, 4, "e")]);
    assert_eq!((file.last_step, file.size, file.original.step), (2, 5, 0));
    assert_eq!(editing.text(&file), "abcde");
    assert_eq!(editing.add(&file, vec![typed(3, 0, "_")]), Ok(3));
    assert_eq!(editing.text(&file), "_abcde");
    assert_eq!(editing.on_disk().as_deref(), Some("abc"));
    let told: Vec<_> = editing.told().iter().map(|it| it.file.last_step).collect();
    assert_eq!(told, [2, 3]);
    // The file on the disk may become anything.
    editing.test.core.media.edit_file(IN_ROOT, "other");
    assert_eq!(editing.text(&file), "_abcde");
}

#[test]
fn a_batch_that_is_sent_again_is_kept_once() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    let batch = vec![typed(2, 4, "e"), typed(3, 5, "f")];
    assert_eq!(editing.add(&file, batch.clone()), Ok(3));
    assert_eq!(editing.add(&file, batch.clone()), Ok(3));
    // Again with what was typed since.
    let more = [batch, vec![typed(4, 6, "g")]].concat();
    assert_eq!(editing.add(&file, more), Ok(4));
    assert_eq!(editing.text(&file), "abcdefg");
}

#[test]
fn the_first_steps_that_are_sent_again_answer_what_is_kept() {
    let editing = Editing::new();
    let first = editing.keep(vec![typed(1, 3, "d")]);
    let again = editing.keep(vec![typed(1, 3, "d"), typed(2, 4, "e")]);
    assert_eq!((&again.id, &again.claim), (&first.id, &first.claim));
    assert_eq!(editing.text(&first), "abcde");
}

#[test]
fn a_missing_step_refuses_all_and_says_where_to_go_on() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    let error = editing.add(&file, vec![typed(3, 4, "f")]).unwrap_err();
    assert_eq!(error.code, DomainErrorCode::Conflict);
    assert_eq!(detail(&error, "lastStep"), "1");
    assert_eq!(reason::<()>(Err(error)), "stepMissing");
    let gap = vec![typed(2, 4, "e"), typed(4, 5, "g")];
    assert_eq!(reason(editing.add(&file, gap)), "stepMissing");
    assert_eq!(editing.text(&file), "abcd");
}

#[test]
fn another_step_with_a_known_number_is_never_passed_over() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    let other = vec![typed(1, 3, "x"), typed(2, 4, "e")];
    assert_eq!(reason(editing.add(&file, other)), "stepDiffers");
    let outside = editing.add(&file, vec![typed(2, 9, "e")]);
    assert_eq!(outside.unwrap_err().code, DomainErrorCode::ValidationError);
    assert_eq!(editing.text(&file), "abcd");
}

#[test]
fn an_undo_of_what_is_not_kept_is_taken() {
    let editing = Editing::new();
    let undo = Step {
        went: 1,
        kind: StepKind::Undo,
        ..typed(5, 0, "z")
    };
    // The view saved step 4 long ago and takes back something from before.
    let file = editing.keep(vec![undo]);
    assert_eq!((file.original.step, file.last_step), (4, 5));
    assert_eq!(editing.text(&file), "zbc");
}

#[test]
fn a_file_is_kept_only_as_the_view_has_it() {
    let editing = Editing::new();
    editing.test.core.media.edit_file(IN_ROOT, "abd");
    let error = editing.try_keep(new(vec![typed(1, 3, "d")])).unwrap_err();
    let digest = sha256(b"abd").map(|byte| format!("{byte:02x}")).concat();
    assert_eq!(detail(&error, "sha256"), format!("\"{digest}\""));
    assert_eq!(reason::<()>(Err(error)), "changed");
    let gone = NewChanges {
        path: test_path("/media/docs/gone.txt"),
        ..new(vec![typed(1, 3, "d")])
    };
    assert_eq!(
        code(&editing.try_keep(gone)),
        Some(DomainErrorCode::NotFound)
    );
    let nothing = editing.try_keep(new(Vec::<Step>::new()));
    assert_eq!(code(&nothing), Some(DomainErrorCode::ValidationError));
}

#[test]
fn a_second_view_neither_begins_anew_nor_goes_on_without_the_claim() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    let second = NewChanges {
        view: "tab-2".to_owned(),
        ..new(vec![typed(1, 3, "x")])
    };
    let error = editing.try_keep(second).unwrap_err();
    assert_eq!(detail(&error, "id"), format!("\"{}\"", file.id.as_str()));
    assert_eq!(reason::<()>(Err(error)), "alreadyChanged");

    let (test, owner) = (&editing.test, &editing.test.owner);
    let claim = &test.use_cases.claim_changed_file;
    let taken = claim.execute(owner, &file.id, "tab-2".to_owned());
    let taken = test.run(taken).unwrap();
    assert_ne!(taken.claim.id, file.claim.id);
    assert_eq!(editing.told().last().unwrap().file.claim, taken.claim);
    // The first view is refused in everything, and what it sent before stays.
    assert_eq!(
        reason(editing.add(&file, vec![typed(2, 4, "e")])),
        "claimed"
    );
    assert_eq!(reason(editing.save(&file, 1)), "claimed");
    let discard = &test.use_cases.discard_changed_file;
    let discarded = discard.execute(owner, &file.id, Some(&file.claim.id), None);
    assert_eq!(reason(test.run(discarded)), "claimed");
    assert_eq!(editing.add(&taken, vec![typed(2, 4, "f")]), Ok(2));
    assert_eq!(editing.text(&file), "abcdf");
}

#[test]
fn another_user_neither_sees_nor_changes_what_is_kept() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    let (test, guest, id) = (&editing.test, guest(), &file.id);
    let cases = &test.use_cases;
    let claim = file.claim.id.clone();
    assert_eq!(
        test.run(cases.list_changed_files.execute(&guest)),
        Ok(KeptChangedFiles {
            files: vec![],
            in_use: vec![]
        })
    );
    let more = MoreSteps {
        claim: claim.clone(),
        steps: kept_steps(vec![typed(2, 4, "x")]),
    };
    let save = SaveRequest {
        claim: claim.clone(),
        up_to: 1,
        plugin_id: PLUGIN.to_owned(),
        is_direct: true,
        shown: None,
    };
    let refusals = [
        code(&test.run(cases.get_changed_file.execute(&guest, id))),
        code(&test.run(cases.read_changed_original.execute(&guest, id))),
        code(&test.run(cases.claim_changed_file.execute(&guest, id, "x".to_owned()))),
        code(&test.run(cases.add_changed_steps.execute(&guest, id, more))),
        code(&test.run(cases.save_changed_file.execute(&guest, id, save))),
        code(
            &test.run(
                cases
                    .discard_changed_file
                    .execute(&guest, id, Some(&claim), None),
            ),
        ),
        code(&test.run(cases.discard_changed_file.execute(&guest, id, None, None))),
    ];
    assert_eq!(refusals, [Some(DomainErrorCode::NotFound); 7]);
    assert_eq!(editing.text(&file), "abcd");
    // Their own changes of the same file are another record.
    let own = cases
        .keep_changed_file
        .execute(&guest, new(vec![typed(1, 0, "x")]));
    assert_ne!(test.run(own).unwrap().id, file.id);
    assert_eq!(editing.text(&file), "abcd");
}

#[test]
fn what_is_too_large_is_refused_and_loses_nothing() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    let huge = "x".repeat(512 * 1024 - 3);
    let error = editing.add(&file, vec![typed(2, 0, &huge)]).unwrap_err();
    assert_eq!(error.code, DomainErrorCode::ValidationError);
    assert_eq!(reason::<()>(Err(error)), "tooLarge");
    assert_eq!(editing.text(&file), "abcd");
    // One byte less is taken.
    assert_eq!(
        editing.add(&file, vec![typed(2, 0, huge.get(1..).unwrap())]),
        Ok(2)
    );

    let large = "x".repeat(256 * 1024 + 1);
    editing
        .test
        .core
        .media
        .seed_file("/docs/large.txt", large.clone());
    let large = NewChanges {
        path: test_path("/media/docs/large.txt"),
        original: sha256(large.as_bytes()),
        ..new(vec![typed(1, 0, "x")])
    };
    assert_eq!(reason(editing.try_keep(large.clone())), "tooLarge");
    // A save made it that long: what is typed after it is kept.
    let after_a_save = NewChanges {
        steps: vec![typed(9, 0, "x").into()],
        ..large
    };
    assert_eq!(editing.try_keep(after_a_save).unwrap().original.step, 8);
}

/// A step that puts `length` bytes in the place of the whole text.
fn whole(number: u64, went: u64, length: usize) -> Step {
    Step {
        went,
        ..typed(number, 0, &"x".repeat(length))
    }
}

#[test]
fn one_step_takes_the_place_of_too_many() {
    let editing = Editing::new();
    let half = 256 * 1024;
    let file = editing.keep(vec![whole(1, 3, half)]);
    let mut last = 1;
    let full = loop {
        match editing.add(&file, vec![whole(last + 1, half as u64, half)]) {
            Ok(step) => last = step,
            refused => break refused,
        }
    };
    assert_eq!(last, 15);
    assert_eq!(reason(full), "tooManySteps");
    let text = editing.text(&file);
    let one = NewChanges {
        replaces: Some((file.id.clone(), file.claim.id.clone())),
        ..new(vec![Step {
            went: 3,
            ..typed(1, 0, &text)
        }])
    };
    let _ = editing.told();
    let instead = editing.try_keep(one.clone()).unwrap();
    assert_eq!(editing.text(&instead), text);
    assert_eq!(instead.started_at, file.started_at);
    assert_eq!(editing.kept(&file), None);
    let ends: Vec<_> = editing.told().iter().map(|it| it.ended).collect();
    assert_eq!(ends, [Some(ChangedFileEnd::Replaced), None]);
    // Sent again, as the answer was lost.
    assert_eq!(editing.try_keep(one).unwrap().id, instead.id);
}

#[test]
fn a_replacement_needs_the_claim_but_no_unchanged_file() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    editing.test.core.media.edit_file(IN_ROOT, "somebody else");
    let one = |claim: &str| NewChanges {
        replaces: Some((file.id.clone(), claim.to_owned())),
        ..new(vec![typed(1, 3, "de")])
    };
    assert_eq!(reason(editing.try_keep(one("old"))), "claimed");
    assert_eq!(editing.text(&file), "abcd");
    let instead = editing.try_keep(one(&file.claim.id)).unwrap();
    assert_eq!(editing.text(&instead), "abcde");
}

#[test]
fn a_replacement_of_what_is_gone_is_an_ordinary_beginning() {
    let editing = Editing::new();
    let gone = NewChanges {
        replaces: Some((ChangedFileId::parse("gone").unwrap(), "claim".to_owned())),
        ..new(vec![typed(1, 3, "d")])
    };
    let file = editing.try_keep(gone).unwrap();
    assert_eq!(editing.text(&file), "abcd");
}

#[test]
fn a_full_disk_refuses_the_steps_and_keeps_what_there_was() {
    let editing = Editing::new();
    let store = &editing.test.core.changed_files;
    store.set_full(true);
    let refused = editing.try_keep(new(vec![typed(1, 3, "d")]));
    assert_eq!(code(&refused), Some(DomainErrorCode::NoSpace));
    store.set_full(false);
    let file = editing.keep(vec![typed(1, 3, "d")]);
    store.set_full(true);
    let refused = editing.add(&file, vec![typed(2, 4, "e")]);
    assert_eq!(code(&refused), Some(DomainErrorCode::NoSpace));
    assert_eq!(
        code(&editing.save(&file, 1)),
        Some(DomainErrorCode::NoSpace)
    );
    assert!(
        editing.test.core.workers.workers.is_empty(),
        "nothing is written that is not noted"
    );
    assert_eq!(editing.text(&file), "abcd");
    store.set_full(false);
    assert_eq!(editing.add(&file, vec![typed(2, 4, "e")]), Ok(2));
}

#[test]
fn discards_what_a_view_or_the_list_no_longer_wants() {
    let editing = Editing::new();
    let discard = &editing.test.use_cases.discard_changed_file;
    let owner = &editing.test.owner;
    for with_claim in [true, false] {
        let file = editing.keep(vec![typed(1, 3, "d")]);
        let claim = with_claim.then_some(file.claim.id.as_str());
        let _ = editing.told();
        let discarded = discard.execute(owner, &file.id, claim, None);
        editing.test.run(discarded).unwrap();
        assert_eq!(editing.kept(&file), None);
        let ended: Vec<_> = editing.told().iter().map(|it| it.ended).collect();
        assert_eq!(ended, [Some(ChangedFileEnd::Discarded)]);
        assert_eq!(editing.on_disk().as_deref(), Some("abc"));
    }
}

#[test]
fn steps_that_nobody_has_seen_are_not_discarded() {
    let editing = Editing::new();
    let discard = &editing.test.use_cases.discard_changed_file;
    let owner = &editing.test.owner;
    let file = editing.keep(vec![typed(1, 3, "d")]);
    assert_eq!(editing.add(&file, vec![typed(2, 4, "e")]), Ok(2));
    let claim = Some(file.claim.id.as_str());
    let seen = discard.execute(owner, &file.id, claim, Some(1));
    assert_eq!(reason(editing.test.run(seen)), "claimed");
    assert_eq!(editing.text(&file), "abcde");
    let all = discard.execute(owner, &file.id, claim, Some(2));
    editing.test.run(all).unwrap();
    assert_eq!(editing.kept(&file), None);
}

#[test]
fn what_an_open_view_shows_never_expires() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    let core = &editing.test.core;
    let shown = editing
        .files
        .show(editing.test.owner.id.clone(), vec![file.id.clone()]);
    let others = editing.files.show(guest().id, vec![file.id.clone()]);
    core.clock.advance(1000);
    let expire = || editing.test.run(editing.files.expire_unused());
    let in_use = |user: &UserIdentity| {
        let list = editing.test.use_cases.list_changed_files.execute(user);
        editing.test.run(list).unwrap().in_use
    };
    assert_eq!(expire(), 0);
    assert_eq!(in_use(&editing.test.owner), std::slice::from_ref(&file.id));
    drop(shown);
    assert_eq!(in_use(&editing.test.owner), []);
    assert_eq!(expire(), 0, "used until a moment ago");
    core.clock.advance(1);
    let _ = editing.told();
    assert_eq!(expire(), 1, "another user holds nothing");
    drop(others);
    assert_eq!(editing.kept(&file), None);
    assert_eq!(editing.told()[0].ended, Some(ChangedFileEnd::Expired));
}

#[test]
fn a_file_that_is_being_saved_never_expires() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    editing.save_job(&file, 1);
    editing.test.core.clock.advance(1000);
    assert_eq!(editing.test.run(editing.files.expire_unused()), 0);
}

#[test]
fn my_text_takes_the_place_of_a_file_that_a_save_made_larger_than_an_editor_opens() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    let theirs = "x".repeat(300 * 1024);
    editing.test.core.media.edit_file(IN_ROOT, theirs.clone());
    let mine = Step {
        went: 300 * 1024,
        ..typed(1, 0, "abcd")
    };
    let instead = NewChanges {
        original: sha256(theirs.as_bytes()),
        replaces: Some((file.id.clone(), file.claim.id.clone())),
        ..new(vec![mine])
    };
    let instead = editing.try_keep(instead).unwrap();
    assert_eq!(editing.text(&instead), "abcd");
}

#[test]
fn what_is_not_kept_any_more_does_not_come_back_without_its_text() {
    let editing = Editing::new();
    let file = editing.keep(vec![typed(1, 3, "d")]);
    let store = &editing.test.core.changed_files;
    editing.test.run(store.remove(&file.id)).unwrap();
    let updated = editing.test.run(store.update(&file, &[]));
    assert_eq!(code(&updated), Some(DomainErrorCode::NotFound));
    let rebased = editing.test.run(store.rebase(&file, b"abcd"));
    assert_eq!(code(&rebased), Some(DomainErrorCode::NotFound));
    assert_eq!(editing.kept(&file), None);
}
