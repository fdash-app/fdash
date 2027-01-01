//! The events the core publishes and whom each is for.

use std::sync::Arc;

use fdash_domain::{DomainError, Job, JobId, JobProgress, UserId, VfsPath, text_enum};
use fdash_json::Json;

use crate::ports::{ChangedFile, PendingSave};
use crate::{JobQuestion, RestartView};

/// Events the core publishes. The transport forwards each only to the clients allowed to see it
/// (G23): job, settings and per-user data events to their owner's connections, `MountsClosed` to
/// connections that hold one of the roots in use, and `PluginsChanged`, `RootsChanged`,
/// `PluginSettingsChanged` and `Restart` to everyone.
#[derive(Debug, Clone, PartialEq)]
pub enum CoreEvent {
    JobUpdated {
        job: Arc<Job>,
        /// A queued job waits because a restart is scheduled (brief 11.11).
        held_for_restart: bool,
    },
    /// The job was removed from the list (discarded); clients drop it.
    JobRemoved {
        job_id: JobId,
        owner_id: UserId,
    },
    JobProgress {
        job_id: JobId,
        owner_id: UserId,
        progress: JobProgress,
    },
    JobQuestion {
        job_id: JobId,
        owner_id: UserId,
        question: JobQuestion,
    },
    PluginsChanged,
    /// A disk came or went (ADR-0066).
    RootsChanged,
    SettingsChanged {
        user_id: UserId,
        revision: u64,
    },
    /// The settings of a plugin changed (ADR-0052): they are the same for every user, and the event says no value.
    PluginSettingsChanged {
        plugin_id: String,
        revision: u64,
    },
    /// A feature's per-user data changed (ADR-0032): a document (`revision`), an item stored (`id` and
    /// `revision`) or deleted (`id` only).
    UserDataChanged {
        user_id: UserId,
        key: String,
        id: Option<String>,
        revision: Option<u64>,
    },
    /// What is kept of a changed file, or how a save of it ended (ADR-0061).
    ChangedFile(Box<ChangedFileChange>),
    /// A screen of a plugin tells what changed, or ended (ADR-0050).
    ScreenChanged {
        owner_id: UserId,
        session: String,
        change: ScreenChange,
    },
    /// The restart was scheduled, cancelled or is starting (brief 8.4); sent to every client.
    Restart(RestartView),
    /// Mounted roots were closed while possibly in use. Tabs showing them move to the folder of the
    /// outermost source file. Idle mounts close silently.
    MountsClosed {
        /// Root directories of the closed mounts (G24): a mount root is a path, not a configured root.
        roots: Vec<VfsPath>,
        reason: MountsClosedReason,
    },
}

/// What is kept of a changed file now, and what happened to it. Never a part of its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFileChange {
    pub file: ChangedFile,
    /// The last step that a save brought into the file on the disk.
    pub saved_up_to: Option<u64>,
    pub not_saved: Option<NotSaved>,
    /// Nothing is kept any more.
    pub ended: Option<ChangedFileEnd>,
}

/// A save that ended without a change of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotSaved {
    pub save: PendingSave,
    pub reason: NotSavedReason,
}

text_enum! {
    NotSavedReason {
        /// The file is not the one that was opened.
        Changed = "changed",
        Gone = "gone",
        ReadOnly = "readOnly",
        /// Another program holds it.
        InUse = "inUse",
        NoSpace = "noSpace",
        Cancelled = "cancelled",
        /// fdash stopped meanwhile.
        Interrupted = "interrupted",
        /// The job says why.
        Failed = "failed",
    }
}

text_enum! {
    ChangedFileEnd {
        /// All of it is in the file on the disk.
        Saved = "saved",
        Discarded = "discarded",
        /// Another one took its place in one go.
        Replaced = "replaced",
        /// Nobody came back for it.
        Expired = "expired",
    }
}

/// What a plugin's screen tells.
#[derive(Debug, Clone, PartialEq)]
pub enum ScreenChange {
    /// The description of what changed, as the plugin sent it.
    Update(Json),
    /// Nothing more comes; with the error of the plugin when it was not closed.
    Ended(Option<DomainError>),
}

text_enum! {
    MountsClosedReason {
        /// Their plugin was disabled or removed.
        PluginUnavailable = "pluginUnavailable",
        /// Their source file changed or vanished.
        SourceChanged = "sourceChanged",
        ProviderFailed = "providerFailed",
    }
}
