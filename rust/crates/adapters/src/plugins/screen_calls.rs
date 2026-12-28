//! Runs a screen of a plugin and serves it what happens there (ADR-0050).

use std::time::Duration;

use fdash_application::plugins::PluginCaller;
use fdash_application::ports::RunScreen;
use fdash_application::screens::ScreenLink;
use fdash_contracts::plugin_runtime::{ErrorCode, ScreenRequest, ScreensRunParams};
use fdash_contracts::{Wire as _, WireText};
use fdash_domain::{DomainError, Entry};
use fdash_json::{Json, from_integer};
use tokio::time::timeout;

use super::PluginProcess;
use super::mapping::to_runtime_error;
use super::runtime_peer::runtime_error;

/// A plugin that leaves a message for so long hangs, and its host is ended as for any other call.
const TAKES_WITHIN: Duration = Duration::from_secs(10);

impl PluginProcess {
    /// `screens.run`: goes on until the link is closed or the plugin ends it. Being closed is no failure.
    pub(super) async fn run_screen(
        &self,
        screen: RunScreen,
        caller: &PluginCaller,
        limit: Duration,
    ) -> Result<(), DomainError> {
        let link = &*screen.link;
        let request = ScreenRequest {
            screen_id: screen.screen_id.into(),
            opening: opening_of(screen.opening, screen.file.as_ref()),
        };
        let (mut call, _running) = self.begin_screen(caller, &screen.link, |call| {
            ScreensRunParams { call, request }
        })?;
        tokio::select! {
            answer = call.answer() => match answer {
                // The plugin heard of the end first, by its `screen.next`, and may have passed that on.
                Err(error) if !link.is_closed() => Err(self.failure(&error)),
                _ => Ok(()),
            },
            () = hangs(link) => {
                let message = "The plugin does not take what happens on its screen".to_owned();
                Err(self.failure(&runtime_error(ErrorCode::Timeout, message)))
            }
            () = link.closed() => {
                self.cancel(call.id);
                if timeout(limit, call.answer()).await.is_ok() {
                    return Ok(());
                }
                let message = "The plugin does not end its closed screen".to_owned();
                Err(self.failure(&runtime_error(ErrorCode::Timeout, message)))
            }
        }
    }
}

/// What the user interface opened the screen with, and how the file it named is or why it cannot be read.
fn opening_of(opening: Json, file: Option<&Result<Entry, DomainError>>) -> Json {
    let named = opening.as_object().and_then(|fields| fields.get("file"));
    let named = named.and_then(|named| named.as_object()?.get("path"));
    let (Some(fields), Some(path), Some(file)) = (opening.as_object(), named, file) else {
        return opening;
    };
    let entry = file.as_ref().ok();
    let size = entry.and_then(|entry| i64::try_from(entry.size?).ok());
    let problem = file.as_ref().err().map(to_runtime_error);
    let file = [
        ("path", Some(path.clone())),
        ("size", size.map(|size| Json::Number(from_integer(size)))),
        (
            "modifiedAt",
            entry.map(|entry| Json::Number(from_integer(entry.mtime_ms))),
        ),
        ("problem", problem.map(|problem| problem.to_json())),
    ];
    let file = file
        .into_iter()
        .filter_map(|(name, value)| Some((WireText::from(name), value?)));
    let file = Json::Object(file.collect());
    let others = fields.iter().filter(|(name, _)| *name != "file").cloned();
    Json::Object(others.chain([("file".into(), file)]).collect())
}

/// Waits until a message has waited too long.
async fn hangs(link: &ScreenLink) {
    loop {
        let first = link.waiting_since().await;
        if timeout(TAKES_WITHIN, link.taken(first)).await.is_err() {
            return;
        }
    }
}
