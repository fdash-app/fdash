//! The settings of a plugin with the schema of its manifest: what holds on a device, and a change of it.

use fdash_domain::{
    DeviceKind, DomainError, DomainErrorCode, FormCheck, FormSchema, FormValue, FormValues,
};
use fdash_json::{Json, JsonObject, WireText};

use crate::ports::{EventPublisher, PluginSettingsRepository};
use crate::{CoreEvent, Revisioned, SettingsChange, SettingsDocument};

/// What the plugin's server code reads on a device, secrets included: the values chosen for it, else those of
/// Everywhere, else the defaults of the manifest. Only declared fields, with values they take.
pub(super) fn settings_on(
    schema: &FormSchema,
    stored: SettingsDocument,
    device: Option<DeviceKind>,
) -> JsonObject {
    // A field may have become a secret after a set got a value for it.
    let SettingsDocument { values, sets } = stored.only_everywhere(schema.secret_fields());
    let fitting = |values| json_values(fitting(schema, values));
    let sets = sets.into_iter().map(|(name, own)| (name, fitting(own)));
    let sets = sets.collect();
    let values = fitting(values);
    let chosen = SettingsDocument { values, sets }.on_device(device);
    let defaults = json_values(schema.defaults());
    defaults.into_iter().chain(chosen).collect()
}

/// The stored values their fields take now. One stored before the schema changed may no longer fit it, or its field
/// is gone: it is left out.
pub(crate) fn fitting(schema: &FormSchema, stored: JsonObject) -> FormValues {
    let checked = stored.into_iter().filter_map(|entry| {
        let one = Json::Object([entry].into_iter().collect());
        schema.check(&one, FormCheck::Partial).ok()
    });
    checked.flatten().collect()
}

/// The settings after a change of which the schema allows every field it names: declared, with values they take, and no
/// secret in a set (ADR-0053). What it does not name is not looked at.
pub(crate) fn changed_settings(
    schema: &FormSchema,
    current: SettingsDocument,
    change: SettingsChange,
) -> Result<SettingsDocument, DomainError> {
    let SettingsChange { set, fields } = change;
    let refused = fields.iter().filter_map(|(key, value)| {
        let problem = refusal(schema, key, value.is_none(), set)?;
        Some(problem_of(key, problem))
    });
    let refused: Vec<_> = refused.collect();
    if !refused.is_empty() {
        return Err(not_valid(refused));
    }
    let given = fields.iter().filter_map(|(key, value)| {
        let value = value.clone()?;
        Some((key.clone(), value))
    });
    let given = Json::Object(given.collect());
    let given = json_values(schema.check(&given, FormCheck::Partial)?).into_iter();
    let given = given.map(|(key, value)| (key, Some(value)));
    let fields = fields.into_iter().chain(given).collect();
    let defaults = json_values(schema.defaults());
    // A field may have become a secret after a set got a value for it.
    let current = current.only_everywhere(schema.secret_fields());
    Ok(current.changed(SettingsChange { set, fields }, &defaults))
}

/// Checks that every required field has a value, as the user leaves the settings. A field put back has its default, or
/// none, and so has one whose stored value it does not take any more: only a change of that field can mend it.
pub(crate) fn check_complete(
    schema: &FormSchema,
    settings: &SettingsDocument,
) -> Result<(), DomainError> {
    let chosen = json_values(fitting(schema, settings.values.clone()));
    let all = json_values(schema.defaults()).into_iter().chain(chosen);
    let all = Json::Object(all.collect());
    schema.check(&all, FormCheck::Complete).map(drop)
}

/// Stores the settings and tells every client; `CONFLICT` when others were stored since `base_revision`.
pub(crate) async fn save_settings(
    repository: &dyn PluginSettingsRepository,
    events: &dyn EventPublisher,
    plugin_id: &str,
    settings: SettingsDocument,
    base_revision: u64,
) -> Result<Revisioned<SettingsDocument>, DomainError> {
    let saved = repository.save(plugin_id, settings, base_revision).await?;
    events.publish(CoreEvent::PluginSettingsChanged {
        plugin_id: plugin_id.to_owned(),
        revision: saved.revision,
    });
    Ok(saved)
}

fn problem_of(key: &WireText, message: &str) -> Json {
    let problem = [("key", key.clone().into()), ("message", message.into())];
    Json::Object(problem.into_iter().collect())
}

fn not_valid(problems: Vec<Json>) -> DomainError {
    DomainError::new(
        DomainErrorCode::ValidationError,
        "Some values are not valid",
    )
    .with_details([("problems", Json::List(problems))])
}

fn declares(schema: &FormSchema, key: &WireText) -> bool {
    schema.properties.iter().any(|(name, _)| name == key)
}

/// The values that a plugin's own code names, without those that hold on the device already: a plugin that hands back
/// all it has read keeps the defaults of the manifest. A secret is the user's alone.
pub(super) fn named_by_plugin(
    schema: &FormSchema,
    values: &Json,
    current: &JsonObject,
) -> Result<JsonObject, DomainError> {
    let given = json_values(schema.check(values, FormCheck::Partial)?);
    let named = |key: &WireText| given.iter().any(|(name, _)| name == key);
    let secrets = schema.secret_fields().filter(|key| named(key));
    let secrets: Vec<_> = secrets
        .map(|key| problem_of(key, "A plugin cannot change a secret"))
        .collect();
    if !secrets.is_empty() {
        return Err(not_valid(secrets));
    }
    let holds = |entry: &(WireText, Json)| {
        let mut current = current.iter();
        current.any(|(key, value)| (key, value) == (&entry.0, &entry.1))
    };
    Ok(given.into_iter().filter(|entry| !holds(entry)).collect())
}

/// Why a change may not name a field; its value is checked by the schema.
fn refusal(
    schema: &FormSchema,
    key: &WireText,
    is_put_back: bool,
    set: Option<DeviceKind>,
) -> Option<&'static str> {
    if is_put_back && !declares(schema, key) {
        return Some("Unknown field");
    }
    let is_secret = schema.secret_fields().any(|secret| secret == key);
    (is_secret && set.is_some()).then_some("A secret is the same for every device")
}

fn json_values(values: FormValues) -> JsonObject {
    let values = values.into_iter().map(|(key, value)| {
        let value = match value {
            FormValue::Text(text) => text.into(),
            FormValue::Number(number) => Json::Number(number),
            FormValue::Boolean(value) => Json::Bool(value),
            FormValue::List(texts) => Json::List(texts.into_iter().map(Json::from).collect()),
        };
        (key, value)
    });
    values.collect()
}
