//! Opens the described screens of plugins and hands on what happens on them (ADR-0050).

use std::sync::Arc;

use fdash_domain::{DomainError, DomainErrorCode, UserIdentity};

use fdash_json::{Json, JsonObject};

use super::UseCaseDeps;
use super::plugin_screen_files::FilesForScreen;
use super::remembered::place_of;
use crate::plugins::PluginCaller;
use crate::ports::AccessAction;
use crate::screens::{NewScreen, SaidOnScreen};

/// The capability a plugin declares for its screens (ADR-0020).
pub(super) const SCREENS: &str = "screens";

use_case! {
    /// Opens a screen that an enabled plugin declares, with what it remembers for the user on this kind of device. What
    /// it shows comes as events.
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
        deps.declared_screen(plugin_id, screen_id).await?;
        let place = place_of(caller, plugin_id, screen_id);
        let remembered = deps.remembered.get(&place).await?;
        screen.opening = with_remembered(screen.opening, remembered);
        let files = FilesForScreen {
            deps: Arc::clone(deps),
            plugin_id: plugin_id.to_owned(),
            identity: identity.clone(),
        };
        deps.screens.open(caller, screen, Arc::new(files))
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
    /// Refuses a screen that no enabled plugin declares.
    pub(super) async fn declared_screen(
        &self,
        plugin_id: &str,
        screen_id: &str,
    ) -> Result<(), DomainError> {
        let plugin = self.plugin_of_page(plugin_id, &[SCREENS]).await?;
        if plugin.screens.iter().any(|own| own.id == screen_id) {
            return Ok(());
        }
        let message = format!("Plugin '{plugin_id}' has no screen '{screen_id}'");
        Err(DomainError::new(DomainErrorCode::NotFound, message))
    }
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
