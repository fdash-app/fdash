//! The checks a plan passes before it is shown and again before it runs.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use fdash_domain::{
    DomainError, DomainErrorCode, Entry, EntryKind, Operation, Plan, PlanValidationContext,
    UserIdentity, VfsPath, validate_plan,
};
use futures_util::future::join_all;
use futures_util::{StreamExt as _, TryStreamExt as _, stream};

use super::UseCaseDeps;
use crate::mounts::RootResolver;
use crate::plugins::{JobPluginDirectory, not_running_for};
use crate::ports::{AccessAction, AccessPolicy, AccessResource};

/// What checking a plan needs. The use cases have it in `UseCaseDeps`; the tasks of plugins are part of
/// the job coordinator, which `UseCaseDeps` holds.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PlanChecks<'a> {
    pub(crate) access: &'a dyn AccessPolicy,
    pub(crate) resolver: &'a RootResolver,
    pub(crate) plugins: &'a dyn JobPluginDirectory,
    /// Largest content a `writeFile` step may carry (`jobs.maxWriteFileBytes`).
    pub(crate) max_write_file_bytes: u64,
}

impl UseCaseDeps {
    /// A plan checked like a submitted one: access, validation with the roots and plugins, paths. How much content it may bring
    /// was checked when that came in, by the limit of who brought it.
    pub async fn checked_plan(
        &self,
        identity: &UserIdentity,
        plan: Plan,
    ) -> Result<Arc<Plan>, DomainError> {
        let checks = PlanChecks {
            max_write_file_bytes: u64::MAX,
            ..self.plan_checks()
        };
        check_plan(checks, identity, plan).await
    }

    pub(crate) fn plan_checks(&self) -> PlanChecks<'_> {
        PlanChecks {
            access: &*self.access,
            resolver: &self.resolver,
            plugins: &*self.job_plugins,
            max_write_file_bytes: self.limits.max_write_file_bytes,
        }
    }

    /// Asks for everything the plan reads and changes, without a look at any of it.
    pub async fn check_plan_access(
        &self,
        identity: &UserIdentity,
        plan: &Plan,
    ) -> Result<(), DomainError> {
        check_access(&*self.access, identity, plan).await
    }
}

/// [`UseCaseDeps::checked_plan`] for whoever has no `UseCaseDeps`.
pub(crate) async fn check_plan(
    checks: PlanChecks<'_>,
    identity: &UserIdentity,
    plan: Plan,
) -> Result<Arc<Plan>, DomainError> {
    check_access(checks.access, identity, &plan).await?;
    if let Some(error) = not_running_for(checks.plugins, &plan) {
        return Err(error);
    }
    validate_with_roots(checks, &plan).await?;
    // What an undo does not find any more it leaves out, by its guards.
    if plan.undo.is_none() {
        check_paths(checks.resolver, &plan).await?;
    }
    let plan = with_links(checks.resolver, plan).await?;
    Ok(Arc::new(plan))
}

/// Asks the access policy for `Read` on everything a plan reads and `Write` on everything it changes.
/// The checks run together; the first refusal is returned. (A batch call on the policy is left for
/// per-path rules, G28: v1 allows everything.)
async fn check_access(
    access: &dyn AccessPolicy,
    identity: &UserIdentity,
    plan: &Plan,
) -> Result<(), DomainError> {
    let mut seen = HashSet::new();
    let mut requests = Vec::new();
    for operation in &plan.operations {
        let (sources, writes) = (operation.sources(), operation.writes());
        let reads = sources.iter().map(|path| (AccessAction::Read, path));
        let writes = writes.iter().map(|path| (AccessAction::Write, path));
        for (action, path) in reads.chain(writes) {
            if seen.insert((action == AccessAction::Write, path.clone())) {
                requests.push((action, path.clone()));
            }
        }
    }
    let checks = requests
        .iter()
        .map(|(action, path)| access.check(identity, *action, AccessResource::Path(path.clone())));
    join_all(checks).await.into_iter().collect()
}

/// Pure validation (domain `validate_plan`) with the capabilities of every root the plan touches and,
/// for plugin operations, the output kinds the enabled plugins declare.
async fn validate_with_roots(checks: PlanChecks<'_>, plan: &Plan) -> Result<(), DomainError> {
    let mut roots = HashMap::new();
    for operation in &plan.operations {
        let writes = operation.writes();
        for path in operation.sources().iter().chain(&*writes) {
            if !roots.contains_key(path.root_key()) {
                let root = checks.resolver.root(path).await?;
                roots.insert(path.root_key().clone(), root.capabilities);
            }
        }
    }
    let is_plugin = |operation: &Operation| matches!(operation, Operation::Plugin(_));
    let declared = if plan.operations.iter().any(is_plugin) {
        checks.plugins.operations().await?
    } else {
        Vec::new()
    };
    let outputs: HashMap<_, _> = declared
        .iter()
        .map(|operation| {
            let id = (&*operation.plugin_id, &*operation.operation_id);
            (id, operation.output)
        })
        .collect();
    let context = PlanValidationContext {
        roots: &roots,
        plugin_output_kind: &|plugin, operation| outputs.get(&(plugin, operation)).copied(),
        max_write_file_bytes: checks.max_write_file_bytes,
    };
    validate_plan(plan, &context)
}

/// The plan with what the preview says of the files it changes: how many names each has. A file that is
/// gone stays in the plan, because the job leaves it out and goes on, as it does with one that changed.
async fn with_links(resolver: &RootResolver, mut plan: Plan) -> Result<Plan, DomainError> {
    let paths: Vec<_> = plan.edits().map(|(_, edit)| edit.path.clone()).collect();
    let lookups = paths.into_iter().map(|path| async move {
        match entry_of(resolver, &path).await {
            Ok(entry) if entry.kind == EntryKind::File => Ok(entry.links),
            Ok(_) => {
                let message = "Only a file can be edited, not a link or a folder";
                Err(DomainError::new(DomainErrorCode::ValidationError, message)
                    .with_details([("path", path.to_string().into())]))
            }
            Err(error) if error.code == DomainErrorCode::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    });
    let links = stream::iter(lookups).buffered(PATH_CHECK_CONCURRENCY);
    let links: Vec<Option<u64>> = links.try_collect().await?;
    let edits = plan
        .operations
        .iter_mut()
        .filter_map(|operation| match operation {
            Operation::EditFile(edit) => Some(edit),
            _ => None,
        });
    for (edit, links) in edits.zip(links) {
        edit.links = links;
    }
    Ok(plan)
}

/// Items looked up at once while checking a plan's paths (a large selection names thousands).
const PATH_CHECK_CONCURRENCY: usize = 16;

/// What is checked about a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum PathCheck {
    Exists,
    Folder,
    /// A folder, or nothing yet.
    FolderOrMissing,
}

/// Checks that need I/O, done once here and again by the worker before every step: sources exist and
/// the folders receiving new items exist and are folders, unless an earlier `Mkdir` of the plan
/// creates them (a folder tree). An existing target is not an error: the plan's conflict policy
/// decides about it while the job runs; but a folder to create where a file is cannot be decided
/// (`ALREADY_EXISTS`). Each path is looked at once (a copy of many files into one folder looks that
/// folder up once), several at a time; the first problem in plan order is reported.
async fn check_paths(resolver: &RootResolver, plan: &Plan) -> Result<(), DomainError> {
    let lookups = path_checks(plan)
        .into_iter()
        .map(|(check, path)| async move {
            let entry = entry_of(resolver, &path).await;
            let kind = entry.map(|entry| check.kind_of(&entry));
            check.problem(&path, kind)
        });
    let mut results = stream::iter(lookups).buffered(PATH_CHECK_CONCURRENCY);
    while let Some(result) = results.next().await {
        result?;
    }
    Ok(())
}

/// Every check a plan needs, each once, in plan order.
fn path_checks(plan: &Plan) -> Vec<(PathCheck, VfsPath)> {
    let mut seen = HashSet::new();
    let mut checks = Vec::new();
    let mut add = |check, path: &VfsPath| {
        if seen.insert((check, path.clone())) {
            checks.push((check, path.clone()));
        }
    };
    let mut created = HashSet::new();
    for operation in &plan.operations {
        let is_edit = matches!(operation, Operation::EditFile(_));
        // The edited file itself is looked at by `with_links`.
        for source in operation.sources().iter().skip(usize::from(is_edit)) {
            add(PathCheck::Exists, source);
        }
        if is_edit {
            continue;
        }
        for parent in operation.targets().iter().filter_map(VfsPath::parent) {
            if !created.contains(&parent) {
                add(PathCheck::Folder, &parent);
            }
        }
        if let Operation::Mkdir { path } = operation {
            add(PathCheck::FolderOrMissing, path);
            created.insert(path.clone());
        }
    }
    checks
}

async fn entry_of(resolver: &RootResolver, path: &VfsPath) -> Result<Entry, DomainError> {
    let provider = resolver.provider(path).await?;
    provider.stat(path).await
}

impl PathCheck {
    /// What this check takes the item for. New items go into a folder also through a link to it; an item that is to
    /// be a folder itself is the link.
    fn kind_of(self, entry: &Entry) -> EntryKind {
        match self {
            Self::Folder if entry.leads_to_folder() => EntryKind::Directory,
            _ => entry.kind,
        }
    }

    fn problem(
        self,
        path: &VfsPath,
        kind: Result<EntryKind, DomainError>,
    ) -> Result<(), DomainError> {
        let refused = |code, message| {
            Err(DomainError::new(code, message).with_details([("path", path.to_string().into())]))
        };
        match (self, kind) {
            (Self::FolderOrMissing, Err(error)) if error.code == DomainErrorCode::NotFound => {
                Ok(())
            }
            (_, Err(error)) => Err(error),
            (Self::Exists, Ok(_)) | (_, Ok(EntryKind::Directory)) => Ok(()),
            (Self::Folder, Ok(_)) => refused(
                DomainErrorCode::NotADirectory,
                "The target folder is not a folder",
            ),
            (Self::FolderOrMissing, Ok(_)) => refused(
                DomainErrorCode::AlreadyExists,
                "An item of that name exists and is not a folder",
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use fdash_domain::{
        ConflictPolicy, DomainError, DomainErrorCode, Operation, Plan, PlanId, PlanOrigin,
        UserIdentity, VfsPath,
    };
    use fdash_json::Json;

    use super::{PathCheck, path_checks};
    use crate::ports::{AccessAction, AccessResource};
    use crate::testing::{FixedAccessPolicy, TestCore, test_path as p};

    fn plan(operations: impl Into<Vec<Operation>>) -> Plan {
        Plan {
            id: PlanId::parse("p1").unwrap(),
            title: "Plan".into(),
            origin: PlanOrigin::Core,
            operations: operations.into(),
            conflict_policy: ConflictPolicy::Ask,
            undo: None,
            shows: None,
        }
    }

    fn copy(from: &str, to: &str) -> Operation {
        let (from, to) = (p(from), p(to));
        Operation::Copy { from, to }
    }

    fn mkdir(path: &str) -> Operation {
        Operation::Mkdir { path: p(path) }
    }

    fn check(core: &TestCore, plan: &Plan) -> Result<Arc<Plan>, DomainError> {
        let deps = core.deps();
        core.run(deps.checked_plan(&UserIdentity::owner(), plan.clone()))
    }

    fn refusal(operations: impl Into<Vec<Operation>>) -> (DomainErrorCode, Option<String>) {
        let core = TestCore::new(FixedAccessPolicy::allow());
        let error = check(&core, &plan(operations)).unwrap_err();
        let details = error.details.as_ref();
        let path = details.and_then(|details| details.get("path"));
        let path = path.and_then(Json::as_text);
        (error.code, path.map(|path| path.to_string_lossy().into()))
    }

    #[test]
    fn passes_a_plan_whose_paths_are_there_or_made_by_it() {
        let core = TestCore::new(FixedAccessPolicy::allow());
        let plan = plan([
            mkdir("/media/new"),
            mkdir("/media/new/deep"),
            copy("/media/docs/a.txt", "/media/new/deep/a.txt"),
            copy("/media/docs", "/backup/docs"),
        ]);
        assert_eq!(*check(&core, &plan).unwrap(), plan);
    }

    #[test]
    fn names_the_first_problem_in_the_order_of_the_plan() {
        let missing = |path: &str| (DomainErrorCode::NotFound, Some(path.to_owned()));
        let gone = [
            copy("/media/one", "/media/out/one"),
            copy("/media/two", "/media/out/two"),
        ];
        assert_eq!(refusal(gone), missing("/media/one"));
        let no_folder = copy("/media/docs/a.txt", "/media/none/a.txt");
        assert_eq!(refusal([no_folder]), missing("/media/none"));
        let into_file = copy("/media/docs", "/media/docs/a.txt/docs");
        let (code, _) = refusal([into_file]);
        assert_eq!(code, DomainErrorCode::ValidationError);
        let file = Some("/media/docs/a.txt".to_owned());
        let below_file = copy("/media/out", "/media/docs/a.txt/out");
        let refused = (DomainErrorCode::NotADirectory, file.clone());
        assert_eq!(refusal([below_file]), refused);
        let over_file = mkdir("/media/docs/a.txt");
        assert_eq!(refusal([over_file]), (DomainErrorCode::AlreadyExists, file));
    }

    #[test]
    fn looks_at_each_path_once() {
        let checks = path_checks(&plan([
            mkdir("/media/new"),
            copy("/media/a", "/media/new/a"),
            copy("/media/b", "/media/out/b"),
            copy("/media/c", "/media/out/c"),
        ]));
        let expected = [
            (PathCheck::Folder, "/media"),
            (PathCheck::FolderOrMissing, "/media/new"),
            (PathCheck::Exists, "/media/a"),
            (PathCheck::Exists, "/media/b"),
            (PathCheck::Folder, "/media/out"),
            (PathCheck::Exists, "/media/c"),
        ];
        assert_eq!(checks, expected.map(|(check, path)| (check, p(path))));
    }

    #[test]
    fn asks_to_read_the_sources_and_to_write_what_changes() {
        let core = TestCore::new(FixedAccessPolicy::allow());
        let (from, to) = (p("/media/docs/a.txt"), p("/media/out/a.txt"));
        let moved = plan([Operation::Move {
            from: from.clone(),
            to: to.clone(),
        }]);
        check(&core, &moved).unwrap();
        let asked = |action, path: &VfsPath| (action, AccessResource::Path(path.clone()));
        let expected = [
            asked(AccessAction::Read, &from),
            asked(AccessAction::Write, &from),
            asked(AccessAction::Write, &to),
        ];
        assert_eq!(core.access.checks.all(), expected);

        let core = TestCore::new(FixedAccessPolicy::deny());
        let refused = check(&core, &moved).unwrap_err();
        assert_eq!(refused.code, DomainErrorCode::PermissionDenied);
    }
}
