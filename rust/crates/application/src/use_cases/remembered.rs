//! What the screens of a plugin remember for the user (ADR-0060): changed, listed and forgotten.

use fdash_domain::{DeviceKind, DomainError, DomainErrorCode, UserIdentity};
use fdash_json::JsonObject;

use crate::plugins::PluginCaller;
use crate::ports::{AccessAction, RememberedPlace};

/// The most one screen remembers for a user on one kind of device, as JSON text: `REMEMBERED_MAX_BYTES` of the
/// contracts. A plugin has no more places than its manifest has screens, so this bounds all of it.
pub const MAX_REMEMBERED_BYTES: usize = 16 * 1024;

use_case! {
    /// Stores the values that the user changed on a screen, for the kind of device they use. Only for a screen that
    /// an enabled plugin declares.
    RememberOnScreen
}

impl RememberOnScreen {
    pub async fn execute(
        &self,
        caller: &PluginCaller,
        (plugin_id, screen_id): (&str, &str),
        values: JsonObject,
    ) -> Result<(), DomainError> {
        let deps = &self.deps;
        let action = AccessAction::Control;
        let identity = &caller.identity;
        deps.check_plugin(identity, action, plugin_id).await?;
        deps.declared_screen(plugin_id, screen_id).await?;
        let place = place_of(caller, plugin_id, screen_id);
        let remembered = &deps.remembered;
        let merged = remembered.merge(&place, values, MAX_REMEMBERED_BYTES);
        if merged.await? {
            return Ok(());
        }
        let message = format!("A screen remembers at most {MAX_REMEMBERED_BYTES} bytes");
        let code = DomainErrorCode::ValidationError;
        Err(DomainError::new(code, message))
    }
}

use_case! {
    /// Forgets what a screen remembers for the user on the kind of device they use. The plugin may be off, or have
    /// no such screen any more.
    ForgetOnScreen
}

impl ForgetOnScreen {
    pub async fn execute(
        &self,
        caller: &PluginCaller,
        (plugin_id, screen_id): (&str, &str),
    ) -> Result<(), DomainError> {
        let deps = &self.deps;
        let action = AccessAction::Control;
        let identity = &caller.identity;
        deps.check_plugin(identity, action, plugin_id).await?;
        let place = place_of(caller, plugin_id, screen_id);
        deps.remembered.forget(&place).await
    }
}

use_case! {
    /// Which screens of a plugin remember something for the user, and on which kind of device.
    ListRemembered
}

impl ListRemembered {
    pub async fn execute(
        &self,
        identity: &UserIdentity,
        plugin_id: &str,
    ) -> Result<Vec<(String, Option<DeviceKind>)>, DomainError> {
        let deps = &self.deps;
        let action = AccessAction::Read;
        deps.check_plugin(identity, action, plugin_id).await?;
        let places = deps.remembered.list(plugin_id, &identity.id).await?;
        let places = places.into_iter();
        Ok(places
            .map(|place| (place.screen_id, place.device))
            .collect())
    }
}

use_case! {
    /// Forgets what all screens of a plugin remember for the user, on every kind of device.
    ForgetRemembered
}

impl ForgetRemembered {
    pub async fn execute(
        &self,
        identity: &UserIdentity,
        plugin_id: &str,
    ) -> Result<(), DomainError> {
        let deps = &self.deps;
        let action = AccessAction::Control;
        deps.check_plugin(identity, action, plugin_id).await?;
        deps.remembered.forget_all(plugin_id, &identity.id).await
    }
}

pub(super) fn place_of(caller: &PluginCaller, plugin_id: &str, screen_id: &str) -> RememberedPlace {
    RememberedPlace {
        plugin_id: plugin_id.to_owned(),
        owner: caller.identity.id.clone(),
        screen_id: screen_id.to_owned(),
        device: caller.device,
    }
}
