//! The key-value data and settings that plugin code may read and write, with their limits.

use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use fdash_domain::{DomainError, DomainErrorCode, FormSchema};
use fdash_json::{Json, JsonObject, WireText, from_integer};

use super::settings::{changed_settings, named_by_plugin, save_settings, settings_on};
use super::{PluginStoreAccess, PluginStoreCaller, PluginStoreRequest, StoreScope};
use crate::SettingsChange;
use crate::ports::{
    AccessAction, AccessPolicy, AccessResource, EventPublisher, PluginKvScope, PluginKvStore,
    PluginRegistry, PluginSettingsRepository,
};

/// Limits that keep one plugin from filling the database (decisions log "M5: plugin KV limits"). A key
/// is counted in UTF-16 code units (the length of a JavaScript string), so one of characters outside
/// the BMP holds fewer characters.
pub const MAX_PLUGIN_KEY_UNITS: usize = 256;
pub const MAX_PLUGIN_VALUE_BYTES: usize = 64 * 1024;
/// All values of a plugin with their keys, of every user and the global ones.
pub const MAX_PLUGIN_STORE_BYTES: u64 = 64 * 1024 * 1024;

/// What the settings of plugins need besides their values.
#[derive(Debug, Clone)]
pub struct PluginStoreSettings {
    /// Knows the fields with their defaults.
    pub plugins: Arc<dyn PluginRegistry>,
    pub access: Arc<dyn AccessPolicy>,
    pub events: Arc<dyn EventPublisher>,
}

/// Plugin key-value data and settings for plugin code (brief 8.5 `t.kv`, `t.settings`): `User` scope
/// is the caller's, `Global` the instance's. The plugin id comes from the process the request arrived
/// on, never from the plugin, so a plugin reaches only its own data.
#[derive(Debug)]
pub struct PluginStore {
    kv: Arc<dyn PluginKvStore>,
    settings: Arc<dyn PluginSettingsRepository>,
    /// Made after the plugin hosts, which need this store.
    around: OnceLock<PluginStoreSettings>,
}

impl PluginStore {
    pub fn new(kv: Arc<dyn PluginKvStore>, settings: Arc<dyn PluginSettingsRepository>) -> Self {
        Self {
            kv,
            settings,
            around: OnceLock::new(),
        }
    }

    /// Gives the store the rest, once. Until then no plugin has settings.
    pub fn connect(&self, around: PluginStoreSettings) {
        // A second one would be a mistake of the composition; the first one stays.
        let _ = self.around.set(around);
    }

    /// The fields of the plugin's settings, and what is around them.
    async fn declared(
        &self,
        plugin_id: &str,
    ) -> Result<Option<(&PluginStoreSettings, FormSchema)>, DomainError> {
        let Some(around) = self.around.get() else {
            return Ok(None);
        };
        let plugin = around.plugins.get(plugin_id).await?;
        Ok(plugin.settings.clone().map(|schema| (around, schema)))
    }

    /// The settings that hold on the caller's device.
    async fn settings(&self, caller: &PluginStoreCaller) -> Result<JsonObject, DomainError> {
        let plugin_id = caller.plugin_id.as_str();
        let Some((_, schema)) = self.declared(plugin_id).await? else {
            return Ok(JsonObject::default());
        };
        let stored = self.settings.get(plugin_id).await?.value;
        Ok(settings_on(&schema, stored, caller.device))
    }

    /// Changes the named settings on the caller's device, and answers all that hold there then. Only what is named is
    /// checked: a required field without a value is for the user to fill in, not a reason to refuse another one.
    async fn save_settings(
        &self,
        caller: &PluginStoreCaller,
        values: &Json,
    ) -> Result<JsonObject, DomainError> {
        let (plugin_id, set) = (caller.plugin_id.as_str(), caller.device);
        let Some((around, schema)) = self.declared(plugin_id).await? else {
            let message = "The plugin declares no settings";
            return Err(DomainError::new(DomainErrorCode::NotFound, message));
        };
        let resource = AccessResource::Plugin(plugin_id.to_owned());
        let access = &around.access;
        let allowed = access.check(&caller.identity, AccessAction::Manage, resource);
        allowed.await?;
        loop {
            let stored = self.settings.get(plugin_id).await?;
            let current = settings_on(&schema, stored.value.clone(), set);
            let named = named_by_plugin(&schema, values, &current).map_err(with_problems)?;
            if named.is_empty() {
                return Ok(current);
            }
            let change = SettingsChange::of(set, named);
            let next = changed_settings(&schema, stored.value, change).map_err(with_problems)?;
            let (settings, events) = (&*self.settings, &*around.events);
            match save_settings(settings, events, plugin_id, next, stored.revision).await {
                Ok(saved) => return Ok(settings_on(&schema, saved.value, set)),
                // Somebody else changed some meanwhile; the plugin named only its own.
                Err(error) if error.code == DomainErrorCode::Conflict => {}
                Err(error) => return Err(error),
            }
        }
    }
}

#[async_trait]
impl PluginStoreAccess for PluginStore {
    async fn handle(
        &self,
        caller: &PluginStoreCaller,
        request: PluginStoreRequest,
    ) -> Result<Option<Json>, DomainError> {
        let plugin_id = caller.plugin_id.as_str();
        let scope = |scope| match scope {
            StoreScope::Global => PluginKvScope::Global,
            StoreScope::User => PluginKvScope::User(caller.identity.id.clone()),
        };
        match request {
            PluginStoreRequest::SettingsGet => Ok(Some(Json::Object(self.settings(caller).await?))),
            PluginStoreRequest::SettingsSet { values } => {
                let settings = self.save_settings(caller, &values).await?;
                Ok(Some(Json::Object(settings)))
            }
            PluginStoreRequest::KvGet { scope: of, key } => {
                check_key(&key)?;
                self.kv.get(plugin_id, &scope(of), &key).await
            }
            PluginStoreRequest::KvSet {
                scope: of,
                key,
                value,
            } => {
                check_key(&key)?;
                check_value(&value)?;
                let scope = scope(of);
                let kv = &self.kv;
                let set = kv.set(plugin_id, &scope, &key, value, MAX_PLUGIN_STORE_BYTES);
                if set.await? {
                    return Ok(None);
                }
                let message =
                    format!("A plugin may store at most {MAX_PLUGIN_STORE_BYTES} bytes in all");
                let code = DomainErrorCode::ValidationError;
                Err(DomainError::new(code, message))
            }
            PluginStoreRequest::KvDelete { scope: of, key } => {
                check_key(&key)?;
                self.kv.delete(plugin_id, &scope(of), &key).await?;
                Ok(None)
            }
            PluginStoreRequest::KvList { scope: of, prefix } => {
                let keys = self.kv.list(plugin_id, &scope(of), prefix.as_ref()).await?;
                Ok(Some(Json::List(keys.into_iter().map(Json::Text).collect())))
            }
        }
    }
}

/// The error with the refused fields in its message: plugin code gets no details.
fn with_problems(mut error: DomainError) -> DomainError {
    let problems = error.details.as_ref();
    let problems = problems.and_then(|details| match details.get("problems")? {
        Json::List(problems) => Some(problems.as_slice()),
        _ => None,
    });
    let problems = problems.unwrap_or_default().iter().filter_map(|problem| {
        let problem = problem.as_object()?;
        let text = |name| Some(problem.get(name)?.as_text()?.to_string_lossy().into_owned());
        Some(format!("'{}': {}", text("key")?, text("message")?))
    });
    let problems: Vec<_> = problems.collect();
    if !problems.is_empty() {
        error.message = problems.join("; ");
    }
    error
}

fn check_key(key: &WireText) -> Result<(), DomainError> {
    let length = key.units().count();
    if (1..=MAX_PLUGIN_KEY_UNITS).contains(&length) {
        return Ok(());
    }
    let message = format!("A key has 1 to {MAX_PLUGIN_KEY_UNITS} UTF-16 code units");
    Err(refused(message, "length", length))
}

fn check_value(value: &Json) -> Result<(), DomainError> {
    let size = value.to_text().len();
    if size <= MAX_PLUGIN_VALUE_BYTES {
        return Ok(());
    }
    let message = format!("A value may have at most {MAX_PLUGIN_VALUE_BYTES} bytes");
    Err(refused(message, "size", size))
}

fn refused(message: String, name: &str, count: usize) -> DomainError {
    let count = Json::Number(from_integer(i64::try_from(count).unwrap_or(i64::MAX)));
    DomainError::new(DomainErrorCode::ValidationError, message).with_details([(name, count)])
}
