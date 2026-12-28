//! What screens remember (ADR-0060): for whom, how much, and until when.

use fdash_application::plugins::{ManifestScreen, PluginCaller};
use fdash_application::ports::{PluginGuestAnswer, PluginGuestCall, RememberedChange};
use fdash_application::screens::NewScreen;
use fdash_application::testing::test_manifest;
use fdash_application::use_cases::MAX_REMEMBERED_BYTES;
use fdash_domain::{DeviceKind, DomainError, DomainErrorCode, UserIdentity};
use fdash_json::{Json, JsonObject, WireText};

use super::plugin_core::{PluginCore, builtin, code, guest};

const TEXT: (&str, &str) = ("viewer", "viewer.text");
const FIND: (&str, &str) = ("viewer", "viewer.find");
const PHONE: Option<DeviceKind> = Some(DeviceKind::Phone);

fn setup() -> PluginCore {
    let plugin = |id: &str| {
        let mut manifest = test_manifest(id);
        manifest.capabilities.uses = vec!["screens".to_owned()];
        let screen = |name: &str| ManifestScreen {
            id: format!("{id}.{name}"),
            title: name.into(),
            shortcuts: Vec::new(),
        };
        manifest.contributes.screens = vec![screen("text"), screen("find")];
        builtin(manifest)
    };
    let test = PluginCore::new([plugin("viewer"), plugin("other")]);
    test.answer_with(|_, _| Ok(PluginGuestAnswer::RunScreen(())));
    test
}

fn on(user: &UserIdentity, device: Option<DeviceKind>) -> PluginCaller {
    let mut caller = PluginCaller::from(user);
    caller.device = device;
    caller
}

fn values<const N: usize>(values: [(&str, Json); N]) -> JsonObject {
    values.into_iter().collect()
}

impl PluginCore {
    fn remember(
        &self,
        caller: &PluginCaller,
        screen: (&str, &str),
        values: JsonObject,
    ) -> Result<(), DomainError> {
        let remember = &self.use_cases.remember_on_screen;
        let names = ["wrap", "size", "split", "note"].map(WireText::from);
        let change = RememberedChange {
            values,
            names: names.into(),
        };
        self.run(remember.execute(caller, screen, change))
    }

    /// What a screen gets when it is opened now.
    fn opened(&self, caller: &PluginCaller, screen: (&str, &str)) -> Option<Json> {
        let session = format!("s{}", self.calls.all().len());
        let opening = [("locale", "en".into()), ("remembered", "made up".into())];
        let new = NewScreen {
            session,
            plugin_id: screen.0.to_owned(),
            screen_id: screen.1.to_owned(),
            opening: Json::Object(values(opening)),
            file: None,
        };
        let open = &self.use_cases.open_plugin_screen;
        self.run(open.execute(caller, new)).unwrap();
        self.core.tasks.settle();
        let (_, call) = self.calls.all().pop().unwrap();
        let PluginGuestCall::RunScreen(screen) = call else {
            panic!("no screen was run");
        };
        screen
            .opening
            .as_object()
            .unwrap()
            .get("remembered")
            .cloned()
    }

    fn remembered_of(&self, user: &UserIdentity) -> Vec<(String, Option<DeviceKind>)> {
        let list = &self.use_cases.list_remembered;
        self.run(list.execute(user, TEXT.0)).unwrap()
    }
}

#[test]
fn each_window_keeps_what_it_changed_and_the_last_change_of_a_value_wins() {
    let test = setup();
    let owner = on(&test.owner, None);
    assert_eq!(test.opened(&owner, TEXT), None);
    let first = values([("wrap", Json::Bool(true)), ("size", 14.into())]);
    test.remember(&owner, TEXT, first).unwrap();
    let second = values([("size", 16.into()), ("split", 30.into())]);
    test.remember(&owner, TEXT, second).unwrap();
    let all = [
        ("wrap", Json::Bool(true)),
        ("size", 16.into()),
        ("split", 30.into()),
    ];
    let all = Json::Object(values(all));
    assert_eq!(test.opened(&owner, TEXT), Some(all));
}

#[test]
fn users_devices_screens_and_plugins_are_kept_apart() {
    let test = setup();
    let owner = on(&test.owner, None);
    test.remember(&owner, TEXT, values([("wrap", Json::Bool(true))]))
        .unwrap();
    for (caller, screen) in [
        (on(&test.owner, PHONE), TEXT),
        (on(&guest(), None), TEXT),
        (owner.clone(), FIND),
        (owner.clone(), ("other", "other.text")),
    ] {
        assert_eq!(test.opened(&caller, screen), None);
    }
    assert!(test.opened(&owner, TEXT).is_some());
}

#[test]
fn one_screen_or_all_of_them_are_forgotten() {
    let test = setup();
    let wrap = || values([("wrap", Json::Bool(true))]);
    let (owner, phone) = (on(&test.owner, None), on(&test.owner, PHONE));
    for (caller, screen) in [(&owner, TEXT), (&phone, TEXT), (&owner, FIND)] {
        test.remember(caller, screen, wrap()).unwrap();
    }
    test.remember(&on(&guest(), None), TEXT, wrap()).unwrap();
    let (viewer, find) = (TEXT.1.to_owned(), FIND.1.to_owned());
    let all = [
        (find.clone(), None),
        (viewer.clone(), None),
        (viewer, PHONE),
    ];
    assert_eq!(test.remembered_of(&test.owner), all);

    let forget = &test.use_cases.forget_on_screen;
    test.run(forget.execute(&owner, TEXT)).unwrap();
    test.run(forget.execute(&owner, TEXT)).unwrap();
    assert_eq!(test.opened(&owner, TEXT), None);
    assert!(test.opened(&phone, TEXT).is_some());

    // The settings page shows a plugin that is off, too.
    test.disable("viewer");
    assert_eq!(test.remembered_of(&test.owner).len(), 2);
    let forget = &test.use_cases.forget_remembered;
    test.run(forget.execute(&test.owner, TEXT.0)).unwrap();
    assert_eq!(test.remembered_of(&test.owner), []);
    assert_eq!(test.remembered_of(&guest()).len(), 1);
}

#[test]
fn too_much_is_refused_and_leaves_what_was_there() {
    let test = setup();
    let owner = on(&test.owner, None);
    test.remember(&owner, TEXT, values([("wrap", Json::Bool(true))]))
        .unwrap();
    let long = "x".repeat(MAX_REMEMBERED_BYTES);
    let refused = test.remember(&owner, TEXT, values([("note", long.as_str().into())]));
    assert_eq!(code(&refused), Some(DomainErrorCode::ValidationError));
    let wrap = Json::Object(values([("wrap", Json::Bool(true))]));
    assert_eq!(test.opened(&owner, TEXT), Some(wrap));
}

#[test]
fn only_a_declared_screen_of_an_enabled_plugin_remembers() {
    let test = setup();
    let owner = on(&test.owner, None);
    let missing = test.remember(&owner, (TEXT.0, "viewer.missing"), JsonObject::default());
    assert_eq!(code(&missing), Some(DomainErrorCode::NotFound));
    test.disable("viewer");
    let off = test.remember(&owner, TEXT, JsonObject::default());
    assert_eq!(code(&off), Some(DomainErrorCode::PluginError));
}
