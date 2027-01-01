//! Which client gets a core event, and in which form.

use std::collections::HashSet;

use fdash_application::{CoreEvent, MountsClosedReason, ScreenChange};
use fdash_contracts::{
    WsServerMessage, WsServerMessageChangedFileChanged, WsServerMessageJobProgress,
    WsServerMessageJobProgressPayload, WsServerMessageJobQuestion,
    WsServerMessageJobQuestionPayload, WsServerMessageJobRemoved, WsServerMessageJobRemovedPayload,
    WsServerMessageJobUpdated, WsServerMessageJobUpdatedPayload, WsServerMessageMountsClosed,
    WsServerMessageMountsClosedPayload, WsServerMessageMountsClosedPayloadReason,
    WsServerMessagePluginSettingsChanged, WsServerMessagePluginSettingsChangedPayload,
    WsServerMessagePluginsChanged, WsServerMessagePluginsChangedPayload,
    WsServerMessageRootsChanged, WsServerMessageRootsChangedPayload, WsServerMessageScreenChanged,
    WsServerMessageScreenChangedPayload, WsServerMessageScreenChangedPayloadEnded,
    WsServerMessageSettingsChanged, WsServerMessageSettingsChangedPayload,
    WsServerMessageSystemRestart, WsServerMessageSystemRestartPayload,
    WsServerMessageUserDataChanged, WsServerMessageUserDataChangedPayload,
};
use fdash_domain::{RootKey, UserId, VfsPath};

use crate::mapping::{changed_file_event_to_dto, map_values, restart_to_dto, to_job_dto};
use crate::wire::{error_to_dto, progress_to_dto, question_to_dto, to_path_dto};

map_values!(reason_to_dto: MountsClosedReason => WsServerMessageMountsClosedPayloadReason {
    PluginUnavailable, SourceChanged, ProviderFailed,
});

/// The wire form of a core event for one connection's user, with the number `seq`, or nothing when that
/// user must not see it (G23): events of jobs, settings, per-user data and changed files go only to their owner.
///
/// `mounts.closed` goes to a connection only with the closed mounts its tabs show (`mounts_in_use`, from
/// `mounts.inUse`); `plugins.changed` and `system.restart` go to everyone.
pub(super) fn route_event(
    event: &CoreEvent,
    seq: u64,
    viewer: &UserId,
    mounts_in_use: &HashSet<RootKey>,
) -> Option<WsServerMessage> {
    let message = match event {
        CoreEvent::JobUpdated {
            job,
            held_for_restart,
        } if job.owner_id == *viewer => {
            let job = to_job_dto(job, None, *held_for_restart);
            let payload = WsServerMessageJobUpdatedPayload { job };
            WsServerMessage::JobUpdated(WsServerMessageJobUpdated { seq, payload })
        }
        CoreEvent::JobRemoved { job_id, owner_id } if owner_id == viewer => {
            let id = job_id.to_string();
            let payload = WsServerMessageJobRemovedPayload { id };
            WsServerMessage::JobRemoved(WsServerMessageJobRemoved { seq, payload })
        }
        CoreEvent::JobProgress {
            job_id,
            owner_id,
            progress,
        } if owner_id == viewer => {
            let payload = WsServerMessageJobProgressPayload {
                id: job_id.to_string(),
                progress: progress_to_dto(progress),
            };
            WsServerMessage::JobProgress(WsServerMessageJobProgress { seq, payload })
        }
        CoreEvent::JobQuestion {
            job_id,
            owner_id,
            question,
        } if owner_id == viewer => {
            let payload = WsServerMessageJobQuestionPayload {
                id: job_id.to_string(),
                question: question_to_dto(question),
            };
            WsServerMessage::JobQuestion(WsServerMessageJobQuestion { seq, payload })
        }
        CoreEvent::SettingsChanged { user_id, revision } if user_id == viewer => {
            let revision = *revision;
            let payload = WsServerMessageSettingsChangedPayload { revision };
            WsServerMessage::SettingsChanged(WsServerMessageSettingsChanged { seq, payload })
        }
        CoreEvent::UserDataChanged {
            user_id,
            key,
            id,
            revision,
        } if user_id == viewer => {
            let payload = WsServerMessageUserDataChangedPayload {
                key: key.as_str().into(),
                id: id.clone(),
                revision: *revision,
            };
            WsServerMessage::UserDataChanged(WsServerMessageUserDataChanged { seq, payload })
        }
        CoreEvent::PluginsChanged | CoreEvent::RootsChanged | CoreEvent::Restart(_) => {
            return for_everyone(event, seq);
        }
        CoreEvent::PluginSettingsChanged {
            plugin_id,
            revision,
        } => {
            let payload = plugin_settings_to_payload(plugin_id, *revision);
            WsServerMessage::PluginSettingsChanged(WsServerMessagePluginSettingsChanged {
                seq,
                payload,
            })
        }
        CoreEvent::MountsClosed { roots, reason } => {
            let payload = shown_mounts_to_payload(roots, *reason, mounts_in_use)?;
            WsServerMessage::MountsClosed(WsServerMessageMountsClosed { seq, payload })
        }
        CoreEvent::ScreenChanged {
            owner_id,
            session,
            change,
        } if owner_id == viewer => {
            let payload = screen_to_payload(session, change);
            WsServerMessage::ScreenChanged(WsServerMessageScreenChanged { seq, payload })
        }
        CoreEvent::ChangedFile(change) if change.file.owner_id == *viewer => {
            let payload = changed_file_event_to_dto(change);
            WsServerMessage::ChangedFileChanged(WsServerMessageChangedFileChanged { seq, payload })
        }
        // Someone else's.
        CoreEvent::JobUpdated { .. }
        | CoreEvent::JobRemoved { .. }
        | CoreEvent::JobProgress { .. }
        | CoreEvent::JobQuestion { .. }
        | CoreEvent::SettingsChanged { .. }
        | CoreEvent::UserDataChanged { .. }
        | CoreEvent::ScreenChanged { .. }
        | CoreEvent::ChangedFile(_) => return None,
    };
    Some(message)
}

/// What says nothing about anybody: every connection gets it.
fn for_everyone(event: &CoreEvent, seq: u64) -> Option<WsServerMessage> {
    match event {
        CoreEvent::PluginsChanged => {
            let payload = WsServerMessagePluginsChangedPayload {};
            Some(WsServerMessage::PluginsChanged(
                WsServerMessagePluginsChanged { seq, payload },
            ))
        }
        CoreEvent::RootsChanged => {
            let payload = WsServerMessageRootsChangedPayload {};
            Some(WsServerMessage::RootsChanged(WsServerMessageRootsChanged {
                seq,
                payload,
            }))
        }
        CoreEvent::Restart(state) => {
            let state = restart_to_dto(state);
            let payload = WsServerMessageSystemRestartPayload { state };
            Some(WsServerMessage::SystemRestart(
                WsServerMessageSystemRestart { seq, payload },
            ))
        }
        _ => None,
    }
}

fn plugin_settings_to_payload(
    plugin_id: &str,
    revision: u64,
) -> WsServerMessagePluginSettingsChangedPayload {
    WsServerMessagePluginSettingsChangedPayload {
        plugin_id: plugin_id.into(),
        revision,
    }
}

/// The closed mounts that the connection shows; nothing when it shows none of them.
fn shown_mounts_to_payload(
    roots: &[VfsPath],
    reason: MountsClosedReason,
    mounts_in_use: &HashSet<RootKey>,
) -> Option<WsServerMessageMountsClosedPayload> {
    let shown = roots
        .iter()
        .filter(|root| mounts_in_use.contains(root.root_key()));
    let roots: Vec<_> = shown.map(to_path_dto).collect();
    let reason = reason_to_dto(reason);
    (!roots.is_empty()).then_some(WsServerMessageMountsClosedPayload { roots, reason })
}

fn screen_to_payload(session: &str, change: &ScreenChange) -> WsServerMessageScreenChangedPayload {
    let session = session.into();
    match change {
        ScreenChange::Update(update) => WsServerMessageScreenChangedPayload {
            session,
            update: Some(update.clone()),
            ended: None,
        },
        ScreenChange::Ended(error) => WsServerMessageScreenChangedPayload {
            session,
            update: None,
            ended: Some(WsServerMessageScreenChangedPayloadEnded {
                error: error.as_ref().map(error_to_dto),
            }),
        },
    }
}
