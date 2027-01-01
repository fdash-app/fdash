//! Reads the configuration, chooses the adapters, wires the core and starts it. It opens no port: a transport
//! is the caller's (the server's is HTTP).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{io, process};

use fdash_adapters::config::{ConfigSource, load_config, to_instance_config};
use fdash_adapters::process::ChildProcessLauncher;
use fdash_adapters::server::{
    JsonPluginSettingsRepository, SqliteChangedFileStore, SqliteJobRepository,
};
use fdash_adapters::system::{
    AllowAllAccessPolicy, InProcessEventBus, JsonLogger, JsonLoggerOptions, LogThreshold,
    ProcessExitLifecycle, SingleUserIdentityProvider, SystemClock, TokioTaskSpawner,
    UuidV7IdGenerator,
};
use fdash_adapters::vfs::{LocalItemLocator, LocalRootRegistry};
use fdash_application::ports::{Clock, IdGenerator as _, Logger, ProcessLauncher, TaskSpawner};
use fdash_application::use_cases::{IdentifyItems, LocateItem};
use fdash_contracts::{FdashConfig, USER_DATA_DEFINITIONS};
use fdash_core_api::modules::{ModuleParts, ModuleRoute};
use fdash_core_api::{CoreApi, CoreApiParts};
use fdash_domain::DomainError;
use fdash_json::Json;

use super::core::{Core, CoreDeps, max_upload_bytes};
use super::event_bus::EventsOf;
use super::open_storage::{OpenedStorage, open_storage, path_styles};
use super::plugin_adapters::{PluginSources, plugin_adapters};
use super::shutdown::{CloseTransport, Shutdown};
use super::stores::{open_database, open_rendition_cache, plan_store, user_stores};
use super::timers::start_timers;
use super::workers::worker_pool;
use crate::environment::{Environment, Installation};
use crate::modules::connect_modules;

pub(crate) struct StartCoreOptions<'start> {
    /// Overrides of the configuration (brief 13, `FDASH_*`), and what child processes need.
    pub(crate) environment: &'start Environment,
    /// Where the core finds its configuration and the programs it starts. The state files, the job
    /// database and the caches live in the folder of `config_file`.
    pub(crate) installation: &'start Installation,
    /// Ends the process; a restart (brief 8.4) asks for code 75, and the host starts it again.
    pub(crate) exit: Box<dyn Fn(u8) + Send + Sync>,
    /// The home folder of the user of this machine, which the desktop app has: it is told as a path in
    /// the storage.
    pub(crate) home: Option<PathBuf>,
}

/// The two ways between an item and its real path.
#[derive(Debug, Clone)]
pub(crate) struct ItemPaths {
    pub(crate) locate: LocateItem,
    pub(crate) identify: IdentifyItems,
}

/// A wired and started core, ready for a transport.
#[derive(Debug)]
pub(crate) struct StartedCore {
    pub(crate) config: FdashConfig,
    pub(crate) api: CoreApi,
    pub(crate) logger: Arc<dyn Logger>,
    /// Real paths, for the desktop app alone: not part of `api` (ADR-0062).
    pub(crate) items: ItemPaths,
    shutdown: Arc<Shutdown>,
}

impl StartedCore {
    /// Registers what closes a transport: shutdown closes each while the core still answers.
    pub(crate) fn on_shutdown(&self, close: CloseTransport) {
        self.shutdown.end_transport(close);
    }

    /// Ends the core: jobs, transports, mounts, plugin hosts, the stores.
    pub(crate) async fn shutdown(&self) -> Result<(), DomainError> {
        self.shutdown.run().await
    }
}

/// Starts the core, needs a tokio runtime. An operator's mistake (an invalid configuration or state file, a
/// folder that cannot be written) is answered as a text for them.
pub(crate) async fn start_core(
    StartCoreOptions {
        environment,
        installation,
        exit,
        home,
    }: StartCoreOptions<'_>,
) -> Result<StartedCore, String> {
    let config = read_config(environment, installation)?;
    let instance = to_instance_config(&config);
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let logger = json_logger(&config, environment, &clock);
    let tasks = task_spawner(&logger);
    // State lives next to the configuration (`<config>/users/<userId>/settings.json`, brief 13).
    let state_dir = installation.state_dir();
    let (settings, user_data) = user_stores(state_dir, &logger).await?;
    let database = Arc::new(open_database(state_dir)?);
    let OpenedStorage {
        roots,
        drives,
        os_paths,
        home,
    } = open_storage(environment, installation, home.as_deref(), &clock).await?;
    let rendition_cache = Arc::new(open_rendition_cache(state_dir, &config, &clock, &logger)?);
    let launcher = child_launcher(environment, installation);
    let (plugins, plugin_tasks) = plugin_adapters(PluginSources {
        config: &config,
        state_dir,
        builtin_dir: &installation.builtin_plugins_dir,
        host_entry: text(&installation.plugin_host_entry)?,
        executable: text(&installation.executable)?,
        host_read_paths: vec![text(&installation.app_dir)?],
        version: installation.version.clone(),
        launcher: Arc::clone(&launcher),
        database: &database,
        settings: Arc::new(JsonPluginSettingsRepository::new(state_dir)),
        clock: Arc::clone(&clock),
        logger: Arc::clone(&logger),
    });
    let module_launcher = Arc::clone(&launcher);
    let pool = worker_pool(
        installation,
        &instance,
        launcher,
        &roots,
        plugin_tasks,
        &logger,
        &clock,
    )?;
    let events = Arc::new(InProcessEventBus::new(Arc::clone(&logger)));
    let (ids, start_id) = ids_of_this_start();
    let shutdown = Arc::new(Shutdown::new(
        Arc::clone(&database),
        Arc::clone(&rendition_cache),
        Arc::clone(&logger),
    ));
    let deps = CoreDeps {
        changed_files: Arc::new(SqliteChangedFileStore::new(Arc::clone(&database))),
        access: Arc::new(AllowAllAccessPolicy),
        clock: Arc::clone(&clock),
        events: events.clone(),
        ids,
        jobs: Arc::new(SqliteJobRepository::new(database, Arc::clone(&logger))),
        lifecycle: Arc::new(lifecycle(&start_id, &shutdown, exit, &logger)),
        logger: Arc::clone(&logger),
        plans: Arc::new(plan_store(&instance, &clock)),
        plugins,
        text_scanner: Arc::new(pool.text_scanner()),
        pool: Arc::new(pool),
        rendition_cache,
        roots: Arc::clone(&roots) as _,
        settings: Arc::new(settings),
        tasks: Arc::clone(&tasks),
        user_data: Arc::new(user_data),
    };
    let core = Arc::new(Core::new(deps.clone(), &instance));
    let modules = module_routes(deps, &core, module_launcher, environment, installation)?;
    shutdown.connect(Arc::clone(&core));
    start_or_end(&core, &shutdown).await?;
    let looked = (drives, &events);
    shutdown.end_timers(start_timers(&core, environment.test_maintenance(), looked, &logger).await);
    let api = CoreApi::new(CoreApiParts {
        use_cases: core.use_cases.clone(),
        identity: Arc::new(SingleUserIdentityProvider),
        logger: Arc::clone(&logger),
        clock,
        tasks,
        events: Arc::new(EventsOf(events)),
        mounts: core.mounts.clone(),
        changed_files: core.changed_files.clone(),
        path_styles: path_styles(&roots),
        user_data: USER_DATA_DEFINITIONS,
        modules,
        max_upload_bytes: max_upload_bytes(&instance),
        version: installation.version.clone(),
        start_id,
        os_paths,
        home,
        validate_responses: environment.validates_responses(),
    });
    Ok(StartedCore {
        config,
        api,
        logger,
        items: item_paths(&core, roots),
        shutdown,
    })
}

/// Real paths of items in the local roots (ADR-0062).
fn item_paths(core: &Core, roots: Arc<LocalRootRegistry>) -> ItemPaths {
    let locator = Arc::new(LocalItemLocator::new(roots));
    let deps = &core.use_case_deps;
    ItemPaths {
        locate: LocateItem::new(Arc::clone(deps), locator.clone()),
        identify: IdentifyItems::new(Arc::clone(deps), locator),
    }
}

async fn start_or_end(core: &Core, shutdown: &Shutdown) -> Result<(), String> {
    if let Err(error) = core.start().await {
        // The reason of the failed start is worth more than one of its end.
        drop(shutdown.run().await);
        return Err(told(&error));
    }
    Ok(())
}

/// Wires the modules (ADR-0056) with the core.
fn module_routes(
    deps: CoreDeps,
    core: &Core,
    launcher: Arc<dyn ProcessLauncher>,
    environment: &Environment,
    installation: &Installation,
) -> Result<Vec<ModuleRoute>, String> {
    connect_modules(&ModuleParts {
        state_dir: installation.state_dir(),
        executable: &text(&installation.executable)?,
        variable: &|name| environment.text(name),
        launcher,
        access: deps.access,
        clock: deps.clock,
        logger: deps.logger,
        plugins: core.plugins.clone(),
        packages: deps.plugins.packages,
        offer: deps.plugins.offer,
        core: Arc::clone(&core.use_case_deps),
    })
}

/// The ids of the core, and one that is new for every start: a reconnecting client then knows its state is from
/// before (G36).
fn ids_of_this_start() -> (Arc<UuidV7IdGenerator>, String) {
    let ids = Arc::new(UuidV7IdGenerator);
    let start_id = ids.next();
    (ids, start_id)
}

fn task_spawner(logger: &Arc<dyn Logger>) -> Arc<dyn TaskSpawner> {
    let runtime = tokio::runtime::Handle::current();
    Arc::new(TokioTaskSpawner::new(runtime, Arc::clone(logger)))
}

/// Starts the core's child processes with the environment of this one.
fn child_launcher(
    environment: &Environment,
    installation: &Installation,
) -> Arc<dyn ProcessLauncher> {
    Arc::new(ChildProcessLauncher::new(
        installation.node.clone().into_os_string(),
        environment.variables().to_vec(),
    ))
}

fn read_config(
    environment: &Environment,
    installation: &Installation,
) -> Result<FdashConfig, String> {
    let env = |name: &str| environment.text(name);
    let source = ConfigSource {
        file: &installation.config_file,
        env: &env,
    };
    load_config(&source).map_err(|error| error.to_string())
}

fn json_logger(
    config: &FdashConfig,
    environment: &Environment,
    clock: &Arc<dyn Clock>,
) -> Arc<dyn Logger> {
    use fdash_contracts::FdashConfigServerLogLevel as Level;
    let level = match config.server.log_level {
        Level::Trace => LogThreshold::Trace,
        Level::Debug => LogThreshold::Debug,
        Level::Info => LogThreshold::Info,
        Level::Warn => LogThreshold::Warn,
        Level::Error => LogThreshold::Error,
        Level::Fatal => LogThreshold::Fatal,
    };
    Arc::new(JsonLogger::new(JsonLoggerOptions {
        level,
        name: "fdash".to_owned(),
        process_id: process::id(),
        host_name: environment.host_name(),
        clock: Arc::clone(clock),
        output: Box::new(io::stdout()),
    }))
}

/// How a restart ends this core: first the core itself, then the process.
fn lifecycle(
    start_id: &str,
    shutdown: &Arc<Shutdown>,
    exit: Box<dyn Fn(u8) + Send + Sync>,
    logger: &Arc<dyn Logger>,
) -> ProcessExitLifecycle {
    let ending = Arc::clone(shutdown);
    let end = move || {
        let ending = Arc::clone(&ending);
        Box::pin(async move { ending.run().await }) as _
    };
    ProcessExitLifecycle::new(start_id.to_owned(), end, exit, Arc::clone(logger))
}

/// A path as the messages and command lines of child processes carry it.
pub(super) fn text(path: &Path) -> Result<String, String> {
    let text = path.to_str().map(str::to_owned);
    text.ok_or_else(|| format!("The path {} is not valid Unicode", path.display()))
}

/// What the operator reads of a failure.
pub(super) fn told(error: &DomainError) -> String {
    let details = error
        .details
        .clone()
        .map(|details| Json::Object(details).to_text());
    format!("{}: {}", error.message, details.unwrap_or_default())
}
