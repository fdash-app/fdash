//! What screens remember, in SQLite.

use fdash_adapters::server::SqliteRememberedStore;
use fdash_application::ports::{RememberedChange, RememberedPlace, RememberedStore};
use fdash_domain::{DeviceKind, UserId};
use fdash_json::{JsonObject, WireText};

use crate::folder::json;
use crate::job_database::JobDatabase;
use crate::run;

fn place(plugin: &str, owner: &str, screen: &str, device: Option<DeviceKind>) -> RememberedPlace {
    RememberedPlace {
        plugin_id: plugin.to_owned(),
        owner: UserId::parse(owner).unwrap(),
        screen_id: screen.to_owned(),
        device,
    }
}

fn values(text: &str) -> JsonObject {
    json(text).as_object().unwrap().clone()
}

/// A change of a plugin that has the names of these tests.
fn change(text: &str) -> RememberedChange {
    let names = ["wrap", "size", "last", "note", "a", "b"].map(WireText::from);
    RememberedChange {
        values: values(text),
        names: names.into(),
    }
}

#[test]
fn changes_are_put_over_what_is_stored_and_outlive_a_restart() {
    run(async {
        let mut db = JobDatabase::new();
        let store = SqliteRememberedStore::new(db.database.clone());
        let text = place("viewer", "owner", "viewer.text", None);
        for one in [r#"{"wrap":true,"size":14}"#, r#"{"size":16,"last":null}"#] {
            let merged = store.merge(&text, change(one), 100).await;
            assert_eq!(merged, Ok(true));
        }
        let grown = change(
            r#"{"note":"a text that is much too long for the room there is in this row, and a bit more"}"#,
        );
        assert_eq!(store.merge(&text, grown, 100).await, Ok(false));
        // With a lower limit it can still get smaller.
        let smaller = store.merge(&text, change(r#"{"size":1}"#), 10).await;
        assert_eq!(smaller, Ok(true));
        db.reopen();
        let store = SqliteRememberedStore::new(db.database.clone());
        let all = values(r#"{"wrap":true,"size":1,"last":null}"#);
        assert_eq!(store.get(&text).await, Ok(all));
    });
}

#[test]
fn places_are_kept_apart_and_forgotten_alone_or_together() {
    run(async {
        let db = JobDatabase::new();
        let store = SqliteRememberedStore::new(db.database.clone());
        let phone = Some(DeviceKind::Phone);
        let places = [
            place("viewer", "owner", "viewer.find", None),
            place("viewer", "owner", "viewer.text", None),
            place("viewer", "owner", "viewer.text", phone),
            place("viewer", "guest", "viewer.text", None),
            place("other", "owner", "other.text", None),
        ];
        for one in &places {
            let merged = store.merge(one, change(r#"{"a":1}"#), 100).await;
            assert_eq!(merged, Ok(true));
        }
        let [find, text, on_phone, guest, other] = &places;
        let of_owner = async || store.list("viewer", &find.owner).await.unwrap();
        assert_eq!(of_owner().await, places[..3]);
        store.forget(text).await.unwrap();
        assert_eq!(store.get(text).await, Ok(JsonObject::default()));
        assert_eq!(of_owner().await, [find.clone(), on_phone.clone()]);
        store.forget_all("viewer", &find.owner).await.unwrap();
        assert_eq!(of_owner().await, []);
        assert!(!store.get(guest).await.unwrap().is_empty());
        store.delete_plugin("viewer").await.unwrap();
        assert!(store.get(guest).await.unwrap().is_empty());
        assert!(!store.get(other).await.unwrap().is_empty());
    });
}

#[test]
fn a_row_that_cannot_be_read_counts_as_nothing_and_is_replaced() {
    run(async {
        let db = JobDatabase::new();
        let store = SqliteRememberedStore::new(db.database.clone());
        let text = place("viewer", "owner", "viewer.text", None);
        store.merge(&text, change(r#"{"a":1}"#), 100).await.unwrap();
        db.execute("UPDATE plugin_remembered SET values_json = '{'");
        assert_eq!(store.get(&text).await, Ok(JsonObject::default()));
        store.merge(&text, change(r#"{"b":2}"#), 100).await.unwrap();
        assert_eq!(store.get(&text).await, Ok(values(r#"{"b":2}"#)));
    });
}

#[test]
fn a_name_that_the_plugin_has_no_more_takes_no_room_after_the_next_change() {
    run(async {
        let db = JobDatabase::new();
        let store = SqliteRememberedStore::new(db.database.clone());
        let text = place("viewer", "owner", "viewer.text", None);
        let old =
            change(r#"{"note":"an older version of the plugin filled the row with it","a":1}"#);
        assert_eq!(store.merge(&text, old, 80).await, Ok(true));
        let mut new = change(r#"{"b":"this did not fit beside the note"}"#);
        new.names.retain(|name| *name != "note");
        assert_eq!(store.merge(&text, new, 80).await, Ok(true));
        let left = values(r#"{"a":1,"b":"this did not fit beside the note"}"#);
        assert_eq!(store.get(&text).await, Ok(left));
    });
}
