//! The settings that plugin code reads and that its screens save.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use fdash_application::plugins::{
    PluginStore, PluginStoreAccess as _, PluginStoreCaller, PluginStoreRequest, PluginStoreSettings,
};
use fdash_application::ports::PluginSettingsRepository;
use fdash_application::testing::{
    FixedAccessPolicy, InMemoryPluginKvStore, InMemoryPluginSettingsRepository, run,
};
use fdash_application::{CoreEvent, Revisioned, SettingsDocument};
use fdash_domain::{
    DeviceKind, DomainError, DomainErrorCode, FormFieldKind, FormSchema, NumberField, TextField,
};
use fdash_json::{Json, JsonObject};

use super::store::{Setup, owner};

const PHONE: Option<DeviceKind> = Some(DeviceKind::Phone);

fn object(text: &str) -> JsonObject {
    Json::parse(text).unwrap().as_object().unwrap().clone()
}

/// `algorithm` ("md5" by default), `limit` (1 by default), `note` without a default, and the secret `key`.
fn schema() -> FormSchema {
    let algorithm = TextField {
        default: Some("md5".into()),
        ..TextField::default()
    };
    let limit = NumberField {
        default: Some(1.0),
        maximum: Some(9.0),
        ..NumberField::default()
    };
    let key = TextField {
        secret: true,
        entry_name: false,
        ..TextField::default()
    };
    let fields = [
        ("algorithm", FormFieldKind::Text(algorithm)),
        ("limit", FormFieldKind::Number(limit)),
        ("note", FormFieldKind::Text(TextField::default())),
        ("key", FormFieldKind::Text(key)),
    ];
    FormSchema {
        properties: fields
            .map(|(key, kind)| (key, kind.into()))
            .into_iter()
            .collect(),
        ..FormSchema::default()
    }
}

impl Setup {
    fn declaring(self) -> Self {
        for plugin in self.plugins.plugins.lock().unwrap().iter_mut() {
            plugin.settings = Some(schema());
        }
        self
    }

    /// Stores what the user chose for Everywhere and for the phone.
    fn store(&self, everywhere: &str, phone: &str) {
        let stored = SettingsDocument {
            values: object(everywhere),
            sets: [(DeviceKind::Phone.as_str(), object(phone))]
                .into_iter()
                .collect(),
        };
        let revision = run(self.settings.get("checksum")).unwrap().revision;
        run(self.settings.save("checksum", stored, revision)).unwrap();
    }

    fn stored(&self) -> SettingsDocument {
        run(self.settings.get("checksum")).unwrap().value
    }

    fn on(&self, device: Option<DeviceKind>) -> String {
        let caller = PluginStoreCaller { device, ..owner() };
        let answer = self.ask(&caller, PluginStoreRequest::SettingsGet);
        answer.unwrap().unwrap().to_text()
    }

    fn save(&self, device: Option<DeviceKind>, values: &str) -> Result<String, DomainError> {
        let caller = PluginStoreCaller { device, ..owner() };
        let values = Json::parse(values).unwrap();
        let answer = self.ask(&caller, PluginStoreRequest::SettingsSet { values })?;
        Ok(answer.unwrap().to_text())
    }

    /// How often clients were told that the settings changed.
    fn told(&self) -> usize {
        let is_change =
            |event: &CoreEvent| matches!(event, CoreEvent::PluginSettingsChanged { .. });
        self.events
            .events
            .take()
            .iter()
            .filter(|event| is_change(event))
            .count()
    }
}

#[test]
fn a_field_that_was_never_saved_has_its_default() {
    let setup = Setup::new().declaring();
    assert_eq!(setup.on(None), r#"{"algorithm":"md5","limit":1}"#);
    setup.store(r#"{"limit":2,"key":"s3cret"}"#, "{}");
    let expected = r#"{"algorithm":"md5","limit":2,"key":"s3cret"}"#;
    assert_eq!(setup.on(None), expected);
    assert_eq!(setup.on(PHONE), expected);
}

#[test]
fn a_plugin_without_settings_reads_none() {
    let setup = Setup::new();
    setup.store(r#"{"limit":2}"#, "{}");
    assert_eq!(setup.on(None), "{}");
    let refused = setup.save(None, r#"{"limit":3}"#).unwrap_err();
    assert_eq!(refused.code, DomainErrorCode::NotFound);
}

#[test]
fn a_device_reads_its_own_values_before_those_of_everywhere() {
    let setup = Setup::new().declaring();
    setup.store(r#"{"algorithm":"sha256","limit":3}"#, r#"{"limit":2}"#);
    assert_eq!(setup.on(None), r#"{"algorithm":"sha256","limit":3}"#);
    assert_eq!(setup.on(PHONE), r#"{"algorithm":"sha256","limit":2}"#);
}

#[test]
fn a_stored_value_that_its_field_no_longer_takes_does_not_count() {
    let setup = Setup::new().declaring();
    // A field that is gone, one of another type now, and one that became a secret.
    setup.store(
        r#"{"gone":1,"algorithm":2,"limit":4,"key":"everywhere"}"#,
        r#"{"limit":"many","key":"phone"}"#,
    );
    let expected = r#"{"algorithm":"md5","limit":4,"key":"everywhere"}"#;
    assert_eq!(setup.on(None), expected);
    assert_eq!(setup.on(PHONE), expected);
}

#[test]
fn a_screen_saves_what_it_names_for_its_device() {
    let setup = Setup::new().declaring();
    let saved = setup.save(None, r#"{"limit":5}"#);
    assert_eq!(saved.unwrap(), r#"{"algorithm":"md5","limit":5}"#);
    assert_eq!(setup.stored().values, object(r#"{"limit":5}"#));
    let saved = setup.save(PHONE, r#"{"limit":6}"#);
    assert_eq!(saved.unwrap(), r#"{"algorithm":"md5","limit":6}"#);
    assert_eq!(setup.on(None), r#"{"algorithm":"md5","limit":5}"#);
    assert_eq!(setup.told(), 2);
}

#[test]
fn what_holds_already_is_not_saved() {
    let setup = Setup::new().declaring();
    // All it has read, with one change: the default stays one.
    setup
        .save(None, r#"{"algorithm":"md5","limit":5}"#)
        .unwrap();
    assert_eq!(setup.stored().values, object(r#"{"limit":5}"#));
    assert_eq!(setup.told(), 1);
    for device in [None, PHONE] {
        setup
            .save(device, r#"{"algorithm":"md5","limit":5}"#)
            .unwrap();
    }
    assert_eq!(run(setup.settings.get("checksum")).unwrap().revision, 1);
    assert_eq!(setup.told(), 0);
    // Back to what holds everywhere: the phone has no value of its own any more.
    setup.save(PHONE, r#"{"limit":6}"#).unwrap();
    setup.save(PHONE, r#"{"limit":5}"#).unwrap();
    assert!(setup.stored().sets.is_empty());
}

#[test]
fn refuses_what_a_field_does_not_take_and_secrets_and_changes_nothing() {
    let setup = Setup::new().declaring();
    setup.store(r#"{"key":"s3cret"}"#, "{}");
    let refused = [
        (r#"{"limit":2,"other":1}"#, "'other': Unknown field"),
        (r#"{"limit":10}"#, "'limit': At most 9"),
        (r#"{"limit":null}"#, "'limit': A number is expected"),
        (r#"{"key":"x"}"#, "'key': A plugin cannot change a secret"),
        (
            r#"{"limit":2,"key":"s3cret"}"#,
            "'key': A plugin cannot change a secret",
        ),
        ("[]", "Form values must be an object"),
    ];
    for (values, message) in refused {
        for device in [None, PHONE] {
            let error = setup.save(device, values).unwrap_err();
            assert_eq!(error.code, DomainErrorCode::ValidationError, "{values}");
            assert_eq!(error.message, message);
        }
    }
    assert_eq!(setup.stored().values, object(r#"{"key":"s3cret"}"#));
    assert_eq!(setup.told(), 0);
}

#[test]
fn saving_needs_the_right_to_manage_the_plugin() {
    let setup = Setup::with(FixedAccessPolicy::deny()).declaring();
    let refused = setup.save(None, r#"{"limit":2}"#).unwrap_err();
    assert_eq!(refused.code, DomainErrorCode::PermissionDenied);
    assert!(setup.stored().values.is_empty());
}

#[test]
fn a_stored_value_that_no_longer_fits_stops_no_other_save() {
    let setup = Setup::new().declaring();
    // Stored before an update lowered the maximum of `limit` and made the secret a text.
    setup.store(r#"{"limit":20,"key":7}"#, "{}");
    let read = r#"{"algorithm":"md5","limit":1}"#;
    assert_eq!(setup.on(None), read);
    // It has the default already.
    assert_eq!(setup.save(None, r#"{"limit":1}"#).unwrap(), read);
    assert_eq!(setup.told(), 0);
    let saved = setup.save(None, r#"{"algorithm":"sha1"}"#).unwrap();
    assert_eq!(saved, r#"{"algorithm":"sha1","limit":1}"#);
    let saved = setup.save(None, r#"{"limit":2}"#).unwrap();
    assert_eq!(saved, r#"{"algorithm":"sha1","limit":2}"#);
    let expected = object(r#"{"limit":2,"key":7,"algorithm":"sha1"}"#);
    assert_eq!(setup.stored().values, expected);
}

#[test]
fn a_missing_required_field_stops_no_save_of_another() {
    let setup = Setup::new().declaring();
    for plugin in setup.plugins.plugins.lock().unwrap().iter_mut() {
        plugin.settings.as_mut().unwrap().required = vec!["note".into()];
    }
    for device in [None, PHONE] {
        let saved = setup.save(device, r#"{"limit":5}"#).unwrap();
        assert_eq!(saved, r#"{"algorithm":"md5","limit":5}"#);
    }
}

/// Somebody else saves `note` right before the first save.
#[derive(Debug)]
struct Interrupted {
    settings: Arc<InMemoryPluginSettingsRepository>,
    is_over: AtomicBool,
}

#[async_trait]
impl PluginSettingsRepository for Interrupted {
    async fn get(&self, plugin_id: &str) -> Result<Revisioned<SettingsDocument>, DomainError> {
        self.settings.get(plugin_id).await
    }

    async fn save(
        &self,
        plugin_id: &str,
        settings: SettingsDocument,
        base_revision: u64,
    ) -> Result<Revisioned<SettingsDocument>, DomainError> {
        if !self.is_over.swap(true, Ordering::Relaxed) {
            let other = SettingsDocument {
                values: object(r#"{"note":"theirs"}"#),
                ..SettingsDocument::default()
            };
            self.settings.save(plugin_id, other, base_revision).await?;
        }
        self.settings.save(plugin_id, settings, base_revision).await
    }
}

#[test]
fn a_change_by_somebody_else_meanwhile_stays() {
    let setup = Setup::new().declaring();
    let settings = Interrupted {
        settings: setup.settings.clone(),
        is_over: AtomicBool::new(false),
    };
    let kv = Arc::new(InMemoryPluginKvStore::default());
    let store = PluginStore::new(kv, Arc::new(settings));
    store.connect(PluginStoreSettings {
        plugins: setup.plugins.clone(),
        access: Arc::new(FixedAccessPolicy::allow()),
        events: setup.events.clone(),
    });
    let values = Json::parse(r#"{"limit":2}"#).unwrap();
    run(store.handle(&owner(), PluginStoreRequest::SettingsSet { values })).unwrap();
    let expected = object(r#"{"note":"theirs","limit":2}"#);
    assert_eq!(setup.stored().values, expected);
}
