//! Use cases, port interfaces and the job coordinator, without any I/O.

mod bounded_cache;
pub mod changed_files;
mod events;
mod file_looks;
pub mod idempotency;
mod instance_config;
mod job_view;
pub mod jobs;
mod keyed_locks;
mod listing_pages;
pub mod mounts;
pub mod plugins;
pub mod ports;
mod questions;
pub mod renditions;
mod restart;
mod restart_coordinator;
mod roots_watch;
pub mod screens;
mod settings;
#[cfg(any(test, feature = "testing"))]
#[expect(
    clippy::expect_used,
    clippy::missing_panics_doc,
    reason = "a test ends where its own setup is wrong"
)]
pub mod testing;
pub mod text_scans;
pub mod use_cases;

pub use events::{
    ChangedFileChange, ChangedFileEnd, CoreEvent, MountsClosedReason, NotSaved, NotSavedReason,
    ScreenChange,
};
pub use instance_config::{
    ChangesConfig, InstanceConfig, JobsConfig, PlansConfig, PluginsConfig, UploadsConfig,
};
pub use job_view::JobView;
pub use keyed_locks::KeyedLocks;
pub use listing_pages::{list_all_entries, list_all_entries_blocking};
pub use questions::{
    Answer, Choice, ChoiceQuestion, ConflictQuestion, InvalidNameQuestion, JobAnswer, JobQuestion,
    Question,
};
pub use restart::{
    RestartControl, RestartJobs, RestartMode, RestartState, RestartView, RunningJobsListener,
};
pub use restart_coordinator::{PendingChanges, RestartCoordinator, RestartCoordinatorDeps};
pub use roots_watch::RootsWatch;
pub use settings::{Revisioned, SettingsChange, SettingsDocument};
