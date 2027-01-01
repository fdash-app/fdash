//! A core API on ports in memory, with the files, jobs and plugins that the probes ask for.

use std::sync::{Arc, Mutex};

use fdash_application::changed_files::ChangedFiles;
use fdash_application::plugins::{
    ColumnType, ManifestScreen, ManifestViewer, PluginColumnDeclaration, PluginCommandDeclaration,
    PluginCommandPlacement, PluginDownloadFormat, PluginDownloadRole, PluginOperationDeclaration,
    PluginPages, PluginPendingChange, ReportCell, ReportColumn, ReportTable,
};
use fdash_application::ports::{
    ChangedFile, ChangedFileClaim, ChangedFileStore as _, JobRepository as _, KeptOriginal,
    KeptStep, KeptText, NewUserDataItem, PlanStore as _, PluginGuestAnswer, PluginGuestCall,
    PluginPackageManager as _, PluginPackageUpload, RequestMeta, UserDataStore as _, byte_source,
};
use fdash_application::screens::NewScreen;
use fdash_application::testing::{
    FakeIdentityProvider, FakeScreenFiles, FixedAccessPolicy, InMemoryPluginPackageManager,
    TestCore, test_manifest, test_path, test_plugin,
};
use fdash_application::use_cases::UseCases;
use fdash_contracts::{
    ApiError, Field, Issue, OtherFields, RouteName, Schema, UserDataDefinition, UserDataShape,
    Wire as _,
};
use fdash_core_api::wire::to_path_dto;
use fdash_core_api::{Answer, ApiRequest, CoreApi, CoreApiParts};
use fdash_domain::{
    ChangedFileId, ClipboardMode, ConflictPolicy, DownloadRun, EntryName, FormField, FormFieldKind,
    FormSchema, JobId, JobStatus, NewJob, Operation, OutputKind, Plan, PlanId, PlanOrigin,
    TextField, UploadConflictPolicy, UploadFileSpec, UploadRun, UserId, UserIdentity,
    create_download_job, create_draft_job, create_plan_job, create_upload_job,
};
use fdash_encodings::TextEncoding;
use fdash_file_changes::{Step, StepKind, sha256};
use fdash_json::{Json, WireText};

use super::event_bus::TestEvents;

pub(crate) const FILE: &str = "/media/docs/a.txt";
pub(crate) const OUT: &str = "/media/out";
pub(crate) const PLUGIN: &str = "checksum";
pub(crate) const COMMAND: &str = "checksum.sha256";
pub(crate) const SCREEN: &str = "checksum.screen";
pub(crate) const OPEN_SCREEN: &str = "session-open";
/// The changes that are kept of [`FILE`], and their claim.
pub(crate) const KEPT: &str = "kept";
pub(crate) const NEW_PACKAGE: &str = "new.fdplug";
pub(crate) const STAGED_TOKEN: &str = "staged-token-0001";
pub(crate) const OS_ROOT: &str = "/srv/media";

static TEXT: Schema = Schema::Text {
    format: None,
    checks: &[],
};
static TEXTS: Schema = Schema::List {
    item: &TEXT,
    checks: &[],
};
static NAMED: Schema = Schema::Object {
    fields: &[Field {
        name: "name",
        required: true,
        schema: &TEXT,
    }],
    others: OtherFields::Refused,
};
static NOTES: UserDataDefinition = UserDataDefinition {
    key: "notes",
    shape: UserDataShape::Document,
    schema: &TEXTS,
    normalize: checked,
    schema_version: 1,
    max_items: None,
    max_value_bytes: None,
    empty: Some("[]"),
};
static SETS: UserDataDefinition = UserDataDefinition {
    key: "sets",
    shape: UserDataShape::Collection,
    schema: &NAMED,
    normalize: checked,
    schema_version: 1,
    max_items: Some(5),
    max_value_bytes: None,
    empty: None,
};

static USER_DATA: &[&UserDataDefinition] = &[&NOTES, &SETS];

fn checked(schema: &'static Schema, value: Json) -> Result<Json, Vec<Issue>> {
    let issues = schema.check(Some(&value));
    if issues.is_empty() {
        Ok(value)
    } else {
        Err(issues)
    }
}

/// A core API on in-memory adapters with one of everything a route can name: a file, a plan, jobs in
/// each state, a draft, an upload and a download job, per-user data, a plugin with a command, a
/// download operation and a page, a staged package and a pending removal.
#[derive(Debug)]
pub(crate) struct TestApi {
    pub(crate) core: TestCore,
    pub(crate) api: CoreApi,
    pub(crate) changed_files: ChangedFiles,
    pub(crate) events: Arc<TestEvents>,
}

impl TestApi {
    pub(crate) fn new() -> Self {
        Self::with(FixedAccessPolicy::allow(), Some(UserIdentity::owner()))
    }

    pub(crate) fn with(access: FixedAccessPolicy, caller: Option<UserIdentity>) -> Self {
        let mut core = TestCore::new(access);
        let mut packages = InMemoryPluginPackageManager::default();
        packages
            .packages
            .insert(NEW_PACKAGE.into(), test_manifest("newplug"));
        packages.installed = Mutex::new([(PLUGIN.into(), "1.0.0".into())].into());
        core.packages = Arc::new(packages);
        core.run(seed(&core));

        let deps = core.deps();
        let changed_files = deps.changed_files.clone();
        let events = Arc::new(TestEvents::default());
        let api = CoreApi::new(CoreApiParts {
            identity: Arc::new(FakeIdentityProvider { fallback: caller }),
            logger: core.logger.clone(),
            clock: core.clock.clone(),
            tasks: Arc::new(core.tasks.clone()),
            events: events.clone(),
            mounts: deps.resolver.clone(),
            changed_files: deps.changed_files.clone(),
            path_styles: fdash_core_api::PathStyles::default(),
            home: None,
            user_data: USER_DATA,
            modules: Vec::new(),
            max_upload_bytes: 1024 * 1024,
            version: "test".into(),
            start_id: "start".into(),
            os_paths: vec![OS_ROOT.into()],
            validate_responses: true,
            use_cases: UseCases::new(deps),
        });
        Self {
            core,
            api,
            changed_files,
            events,
        }
    }

    /// Runs a JSON route.
    pub(crate) fn call(&self, name: RouteName, request: ApiRequest) -> Result<Answer, ApiError> {
        let meta = RequestMeta::default();
        self.core.run(self.api.call(name, request, &meta))
    }
}

/// JSON from text; `{file}` and `{out}` stand for the paths [`FILE`] and [`OUT`].
pub(crate) fn json(text: &str) -> Json {
    let path = |text| to_path_dto(&test_path(text)).to_json_text();
    let text = text.replace("{file}", &path(FILE));
    Json::parse(&text.replace("{out}", &path(OUT))).unwrap()
}

async fn seed(core: &TestCore) {
    let owner = UserIdentity::owner().id;
    seed_changes(core, &owner).await;
    seed_plugin(core);
    seed_jobs(core, &owner).await;
    let item = NewUserDataItem {
        id: "kept".into(),
        value: json(r#"{"name":"k"}"#),
        updated_at: 0,
    };
    let saved = core.user_data.save_item(&owner, "sets", item, None);
    saved.await.unwrap();
    let upload = PluginPackageUpload {
        file_name: NEW_PACKAGE.into(),
        data: byte_source("1"),
        size_bytes: Some(1),
        origin: None,
    };
    let staged = core.packages.stage_install(upload).await.unwrap();
    assert_eq!(staged.token, STAGED_TOKEN);
    core.packages.stage_remove(PLUGIN, false).await.unwrap();
    let screen = NewScreen {
        session: OPEN_SCREEN.into(),
        plugin_id: PLUGIN.into(),
        screen_id: SCREEN.into(),
        file: None,
        opening: Json::Null,
    };
    let files = Arc::new(FakeScreenFiles::default());
    core.screens
        .open(&(&UserIdentity::owner()).into(), screen, files, None)
        .unwrap();
}

/// The file `a` with one step after it.
async fn seed_changes(core: &TestCore, owner: &UserId) {
    let text = KeptText {
        original: b"a".to_vec(),
        steps: vec![KeptStep::from(Step {
            number: 1,
            at: 1,
            went: 0,
            came: b"b".to_vec(),
            kind: StepKind::Typed,
            group: 1,
        })],
    };
    let file = kept_file(owner);
    let created = core.changed_files.create(&file, &text, None);
    assert!(created.await.unwrap());
}

pub(crate) fn kept_file(owner: &UserId) -> ChangedFile {
    ChangedFile {
        id: ChangedFileId::parse(KEPT).unwrap(),
        owner_id: owner.clone(),
        path: test_path(FILE),
        plugin_id: PLUGIN.into(),
        encoding: Some(TextEncoding::Utf8),
        original: KeptOriginal {
            sha256: sha256(b"a"),
            size: 1,
            step: 0,
        },
        last_step: 1,
        size: 2,
        steps_bytes: 65,
        claim: ChangedFileClaim {
            id: KEPT.into(),
            view: "view".into(),
        },
        started_at: 0,
        changed_at: 0,
        used_at: 0,
        saving: None,
        tried: None,
    }
}

fn seed_plugin(core: &TestCore) {
    let download = PluginDownloadRole {
        label: "Zip archive".into(),
        extension: ".zip".into(),
        mime: "application/zip".into(),
    };
    let greeting = FormField::from(FormFieldKind::Text(TextField::default()));
    let mut plugin = test_plugin(test_manifest(PLUGIN));
    plugin.capabilities = vec![
        "frame.tasks".to_owned(),
        "frame.kv".to_owned(),
        "screens".to_owned(),
    ];
    plugin.pending = Some(PluginPendingChange::Remove);
    plugin.commands.push(PluginCommandDeclaration {
        id: COMMAND.into(),
        title: "SHA-256".into(),
        short_title: None,
        placements: vec![PluginCommandPlacement::ContextMenu],
        when: None,
        keys: Vec::new(),
        icon_svg: None,
        variants: Vec::new(),
        category: None,
        page: None,
    });
    plugin.downloads.push(PluginDownloadFormat {
        operation_id: "pack".into(),
        role: download.clone(),
    });
    plugin.settings = Some(FormSchema {
        title: None,
        properties: [(WireText::from("greeting"), greeting)]
            .into_iter()
            .collect(),
        required: Vec::new(),
    });
    plugin.columns.push(PluginColumnDeclaration {
        id: format!("{PLUGIN}.size"),
        title: "Size".into(),
        column_type: ColumnType::Number,
    });
    plugin.viewers.push(ManifestViewer {
        id: format!("{PLUGIN}.view"),
        title: "View".into(),
        page: Some("ui/index.html".into()),
        screen: None,
        reads: None,
        file_types: Vec::new(),
        extensions: vec![".txt".into()],
        mime_types: Vec::new(),
        mobile: Some(true),
        shortcuts: Vec::new(),
    });
    plugin.screens.push(ManifestScreen {
        id: SCREEN.into(),
        title: "Screen".into(),
        shortcuts: Vec::new(),
    });
    let hosts = &core.plugin_hosts;
    hosts.answer_with(|_, call, _| match call {
        PluginGuestCall::RunScreen(_) => Ok(PluginGuestAnswer::RunScreen(())),
        call => panic!("no plugin answers {call:?}"),
    });
    core.plugins.plugins.lock().unwrap().push(plugin);
    let operation = PluginOperationDeclaration {
        plugin_id: PLUGIN.into(),
        operation_id: "pack".into(),
        title: "Pack".into(),
        output: OutputKind::File,
        input_schema: json("{}"),
        download: Some(download),
    };
    core.plugins.operations.lock().unwrap().push(operation);
    let location = format!("/plugins/{PLUGIN}");
    core.plugin_assets.seed(&location, "ui/index.html", "<p>");
    core.plugins.pages.lock().unwrap().push(PluginPages {
        plugin_id: PLUGIN.into(),
        version: "1.0.0".into(),
        location,
        folders: vec![vec!["ui".into()]],
        reads_files: true,
    });
}

async fn seed_jobs(core: &TestCore, owner: &UserId) {
    let new = |id: &str| NewJob {
        id: JobId::parse(id).unwrap(),
        owner_id: owner.clone(),
        now: 0,
    };
    let plan = Arc::new(Plan {
        id: PlanId::parse("plan-seeded").unwrap(),
        title: "Delete".into(),
        origin: PlanOrigin::Core,
        operations: vec![Operation::Delete {
            path: test_path(FILE),
        }],
        conflict_policy: ConflictPolicy::Skip,
        undo: None,
        shows: None,
    });
    core.plans.put(Arc::clone(&plan), owner).await;
    for (id, status) in [
        ("job-running", JobStatus::Running),
        ("job-interrupted", JobStatus::Interrupted),
        ("job-finished", JobStatus::Succeeded),
        ("job-failed", JobStatus::Failed),
    ] {
        let mut job = create_plan_job(new(id), Arc::clone(&plan), None);
        job.status = status;
        core.jobs.save(&job).await.unwrap();
    }
    let report = ReportTable {
        title: None,
        columns: vec![ReportColumn {
            id: "name".into(),
            title: "Name".into(),
            kind: ColumnType::Text,
        }],
        rows: vec![
            [(WireText::from("name"), ReportCell::Text("a.txt".into()))]
                .into_iter()
                .collect(),
        ],
    };
    let finished = JobId::parse("job-finished").unwrap();
    core.jobs.save_report(&finished, &report).await.unwrap();
    let sources = [test_path(FILE)];
    let draft = create_draft_job(new("job-draft"), ClipboardMode::Copy, &sources, |_| true);
    core.jobs.save(&draft.unwrap()).await.unwrap();

    let upload = UploadRun {
        target: test_path(OUT),
        files: vec![UploadFileSpec {
            path: vec![EntryName::parse("sent.txt").unwrap()],
            size: 1,
        }],
        folders: Vec::new(),
        conflict_policy: UploadConflictPolicy::Ask,
    };
    let job = create_upload_job(new("job-upload"), &upload).unwrap();
    let schedulers = core.deps();
    let started = schedulers.uploads.start_upload(job, upload);
    started.await.unwrap();
    let download = DownloadRun {
        plugin_id: PLUGIN.into(),
        operation_id: "pack".into(),
        sources: sources.into(),
        file_name: EntryName::parse("a.txt.zip").unwrap(),
        mime: "application/zip".into(),
    };
    let job = create_download_job(new("job-download"), &download).unwrap();
    let created = schedulers.downloads.create_download(job, download);
    created.await.unwrap();
}
