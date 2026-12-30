//! Opens the described screens of plugins and hands on what happens on them (ADR-0050).

use std::sync::Arc;

use fdash_domain::{DomainError, DomainErrorCode, UserIdentity};

use fdash_json::{Json, JsonObject};

use super::UseCaseDeps;
use super::plugin_screen_files::FilesForScreen;
use super::remembered::place_of;
use crate::plugins::{PluginCaller, PluginView};
use crate::ports::AccessAction;
use crate::screens::{NewScreen, SaidOnScreen, ScreenFiles as _};

/// The capability a plugin declares for its screens (ADR-0020).
pub(super) const SCREENS: &str = "screens";

use_case! {
    /// Opens a screen that an enabled plugin declares, a viewer's with its file, with what it remembers for the user on
    /// this kind of device. What it shows comes as events.
    OpenPluginScreen
}

impl OpenPluginScreen {
    pub async fn execute(
        &self,
        caller: &PluginCaller,
        mut screen: NewScreen,
    ) -> Result<(), DomainError> {
        let deps = &self.deps;
        let (plugin_id, screen_id) = (&screen.plugin_id, &screen.screen_id);
        let action = AccessAction::Control;
        let identity = &caller.identity;
        deps.check_plugin(identity, action, plugin_id).await?;
        let plugin = deps.declared_screen(plugin_id, screen_id).await?;
        let mut viewers = plugin.viewers.iter().chain(&plugin.editors);
        let is_viewer = viewers.any(|own| own.screen.as_ref() == Some(screen_id));
        if is_viewer != screen.file.is_some() {
            let what = if is_viewer {
                "needs a file"
            } else {
                "takes no file"
            };
            let message = format!("The screen '{screen_id}' {what}");
            return Err(DomainError::new(DomainErrorCode::ValidationError, message));
        }
        let place = place_of(caller, plugin_id, screen_id);
        let remembered = deps.remembered.get(&place).await?;
        screen.opening = with_remembered(screen.opening, remembered);
        let files = FilesForScreen {
            deps: Arc::clone(deps),
            plugin_id: plugin_id.to_owned(),
            identity: identity.clone(),
        };
        let file = match &screen.file {
            Some(path) => Some(match files.stat(path, 0).await {
                // The screen opens all the same: from a file that vanished the user steps to the next one.
                Err(error) if is_gone(&error) => Err(error),
                told => Ok(told?),
            }),
            None => None,
        };
        deps.screens.open(caller, screen, Arc::new(files), file)
    }
}

/// The opening with what is stored, in place of what a client may have written there.
fn with_remembered(opening: Json, remembered: JsonObject) -> Json {
    const NAME: &str = "remembered";
    let Json::Object(opening) = opening else {
        return opening;
    };
    let opening = opening.into_iter().filter(|(key, _)| key != NAME);
    let remembered = (!remembered.is_empty()).then(|| (NAME.into(), Json::Object(remembered)));
    Json::Object(opening.chain(remembered).collect())
}

impl UseCaseDeps {
    /// The plugin that declares the screen; refuses a screen that no enabled plugin declares.
    pub(super) async fn declared_screen(
        &self,
        plugin_id: &str,
        screen_id: &str,
    ) -> Result<Arc<PluginView>, DomainError> {
        let plugin = self.plugin_of_page(plugin_id, &[SCREENS]).await?;
        if plugin.screens.iter().any(|own| own.id == screen_id) {
            return Ok(plugin);
        }
        let message = format!("Plugin '{plugin_id}' has no screen '{screen_id}'");
        Err(DomainError::new(DomainErrorCode::NotFound, message))
    }
}

/// Whether the file itself is missing or cannot be reached. What may not be read, or is no file, opens no screen.
const fn is_gone(error: &DomainError) -> bool {
    matches!(
        error.code,
        DomainErrorCode::NotFound | DomainErrorCode::IoError
    )
}

use_case! {
    /// Hands on what happened on an open screen, each message with its number.
    SendScreenMessages
}

impl SendScreenMessages {
    pub async fn execute(
        &self,
        identity: &UserIdentity,
        (plugin_id, screen_id): (&str, &str),
        session: &str,
        said: SaidOnScreen,
    ) -> Result<(), DomainError> {
        let deps = &self.deps;
        let action = AccessAction::Control;
        deps.check_plugin(identity, action, plugin_id).await?;
        let screen = (plugin_id, screen_id);
        deps.screens.send(identity, screen, session, said)
    }
}

use_case! {
    /// Closes a screen; one that is not open is no error.
    ClosePluginScreen
}

impl ClosePluginScreen {
    pub async fn execute(
        &self,
        identity: &UserIdentity,
        (plugin_id, screen_id): (&str, &str),
        session: &str,
    ) -> Result<(), DomainError> {
        let deps = &self.deps;
        let action = AccessAction::Control;
        deps.check_plugin(identity, action, plugin_id).await?;
        let screen = (plugin_id, screen_id);
        deps.screens.close(identity, screen, session);
        Ok(())
    }
}
