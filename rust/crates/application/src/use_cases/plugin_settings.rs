//! Shows and changes the settings of a plugin; a secret is only told to be set.

use fdash_domain::{
    DeviceKind, DomainError, DomainErrorCode, FormSchema, FormValues, UserIdentity,
};
use fdash_json::{JsonObject, Record, WireText};

use super::UseCaseDeps;
use crate::plugins::{changed_settings, check_complete, fitting, save_settings};
use crate::ports::AccessAction;
use crate::{Revisioned, SettingsChange, SettingsDocument};

/// A plugin's settings as the browser may see them (brief 8.8): the schema, the stored values of the
/// fields that are not secret (defaults are the client's to show), and for each secret field only
/// whether it is set. Secret values never leave the server this way.
#[derive(Debug, Clone, PartialEq)]
pub struct PluginSettingsView {
    pub plugin_id: String,
    pub revision: u64,
    pub schema: FormSchema,
    pub values: FormValues,
    /// What differs on a phone (ADR-0053), of the same fields.
    pub phone: FormValues,
    pub secrets: Record<bool>,
}

use_case! {
    /// `GET /plugins/:id/settings` (brief 9): the owner reads a plugin's settings, secrets masked.
    GetPluginSettings
}

impl GetPluginSettings {
    pub async fn execute(
        &self,
        identity: &UserIdentity,
        plugin_id: &str,
    ) -> Result<PluginSettingsView, DomainError> {
        let deps = &self.deps;
        let schema = deps.settings_schema(identity, plugin_id).await?;
        let stored = deps.plugin_settings.get(plugin_id).await?;
        Ok(masked(plugin_id, schema, stored))
    }
}

use_case! {
    /// `GET /plugins/settings`: the settings of every plugin that has some and that the user manages, in the
    /// order of the plugins. One whose stored settings are unreadable is left out: `GetPluginSettings` says why.
    ListPluginSettings
}

impl ListPluginSettings {
    pub async fn execute(
        &self,
        identity: &UserIdentity,
    ) -> Result<Vec<PluginSettingsView>, DomainError> {
        let deps = &self.deps;
        let mut settings = Vec::new();
        for plugin in deps.plugins.list().await? {
            let id = plugin.plugin.id.as_str();
            let Some(schema) = plugin.settings.clone() else {
                continue;
            };
            let allowed = deps.check_plugin(identity, AccessAction::Manage, id).await;
            if allowed.is_err() {
                continue;
            }
            if let Ok(stored) = deps.plugin_settings.get(id).await {
                settings.push(masked(id, schema, stored));
            }
        }
        Ok(settings)
    }
}

use_case! {
    /// `PATCH /plugins/:id/settings` (brief 9): checks the change against the manifest's settings
    /// schema (unknown fields, types, ranges, choices; required fields after the change), then stores
    /// it based on the revision the client saw (ADR-0019). The plugin reads the new values on its next
    /// call (`settings.get`). A set (ADR-0053) takes no secret. Answers the settings as
    /// `GET` does, secrets masked.
    UpdatePluginSettings
}

impl UpdatePluginSettings {
    pub async fn execute(
        &self,
        identity: &UserIdentity,
        plugin_id: &str,
        change: SettingsChange,
        base_revision: u64,
    ) -> Result<PluginSettingsView, DomainError> {
        let deps = &self.deps;
        let schema = deps.settings_schema(identity, plugin_id).await?;
        let repository = &*deps.plugin_settings;
        let current = repository.get(plugin_id).await?.value;
        let is_everywhere = change.set.is_none();
        let next = changed_settings(&schema, current, change)?;
        if is_everywhere {
            check_complete(&schema, &next)?;
        }
        let saved = save_settings(repository, &*deps.events, plugin_id, next, base_revision);
        let updated = saved.await?;
        Ok(masked(plugin_id, schema, updated))
    }
}

impl UseCaseDeps {
    /// The schema of a plugin's settings, for the owner.
    async fn settings_schema(
        &self,
        identity: &UserIdentity,
        plugin_id: &str,
    ) -> Result<FormSchema, DomainError> {
        self.check_plugin(identity, AccessAction::Manage, plugin_id)
            .await?;
        let plugin = self.plugins.get(plugin_id).await?;
        plugin.settings.clone().ok_or_else(|| {
            let message = format!("Plugin '{plugin_id}' has no settings");
            DomainError::new(DomainErrorCode::NotFound, message)
                .with_details([("pluginId", plugin_id.into())])
        })
    }
}

fn masked(
    plugin_id: &str,
    schema: FormSchema,
    stored: Revisioned<SettingsDocument>,
) -> PluginSettingsView {
    let phone = stored.value.set(DeviceKind::Phone).cloned();
    let revision = stored.revision;
    let value = stored.value.values;
    let is_set = |key: &WireText| {
        let mut values = value.iter();
        values.any(|(name, value)| {
            name == key && value.as_text().is_some_and(|text| !text.is_empty())
        })
    };
    let secrets = schema.secret_fields();
    let secrets: Record<bool> = secrets.map(|key| (key.clone(), is_set(key))).collect();
    let is_secret = |key: &WireText| secrets.iter().any(|(name, _)| name == key);
    let shown = |values: JsonObject| {
        let shown = values.into_iter().filter(|(key, _)| !is_secret(key));
        fitting(&schema, shown.collect())
    };
    let (values, phone) = (shown(value), shown(phone.unwrap_or_default()));
    PluginSettingsView {
        plugin_id: plugin_id.to_owned(),
        revision,
        values,
        phone,
        schema,
        secrets,
    }
}
