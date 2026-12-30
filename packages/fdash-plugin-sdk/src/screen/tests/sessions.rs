//! The shared sessions of `packages/contracts/screens`: the same screen, the same messages, the same updates as in TypeScript.
use serde_json::{Value, json};

use super::same_ids::{SameIds, Screen as Shown, sorted};
use super::samples;
use crate::screen::Screen;
use crate::screen::testing::host::TestHost;
use crate::screen::testing::{TestSession, file as file_at};

fn store(host: &TestHost, step: &Value) {
    for (key, value) in step
        .get("kv")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        host.0.borrow_mut().kv.insert(key.clone(), value.clone());
    }
}

fn write_files(host: &TestHost, session: &Value) {
    let files = session.get("files").and_then(Value::as_object);
    for (name, text) in files.into_iter().flatten() {
        let path = file_at("media", [name.as_str()]).path;
        let text = text.as_str().unwrap().into();
        host.0.borrow_mut().files.write(&path, Some(text));
    }
}

fn replay<S: Screen>(name: &str) {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../contracts/screens/sessions");
    let file = std::fs::read_to_string(format!("{folder}/{name}.json")).unwrap();
    let file: Value = serde_json::from_str(&file).unwrap();
    let mut opening = file["opening"].clone();
    let host = TestHost::default();
    store(&host, &file);
    write_files(&host, &file);
    let mut session = TestSession::<S>::open(host.clone(), &opening);
    let (mut ids, mut shared, mut rust) = (SameIds::default(), Shown::default(), Shown::default());
    for step in file["steps"].as_array().unwrap() {
        let what = &step["what"];
        if step.get("restart").is_some() {
            session.close();
            if let Some(state) = session.state() {
                opening["state"] = state;
            }
            let kv = std::mem::take(&mut host.0.borrow_mut().kv);
            let next = TestHost::default();
            write_files(&next, &file);
            next.0.borrow_mut().kv = kv;
            session = TestSession::open(next, &opening);
        }
        store(&session.host, step);
        let messages = step.get("messages").and_then(Value::as_array);
        let messages = messages.into_iter().flatten().cloned().map(|mut message| {
            if let Some(id) = message.get("id").and_then(Value::as_str) {
                message["id"] = ids.to_rust(id).into();
            }
            message
        });
        let messages: Vec<_> = messages.collect();
        let before = session.host.0.borrow().updates.len();
        session.say(
            messages,
            step.get("ms").and_then(Value::as_u64).unwrap_or(30),
        );
        assert_eq!(session.failed(), None, "{name}: {what}");
        let answered = session.host.0.borrow().updates[before..].to_vec();
        let expected = step["updates"].as_array().unwrap();
        for (at, expected) in expected.iter().enumerate() {
            let Some(update) = answered.get(at) else {
                panic!("{name}: {what}: no update {at}, which would be\n{expected:#}");
            };
            shared.take(expected);
            rust.take(update);
            ids.learn(&shared, &rust);
            pretty_eq(
                &ids.shared(update),
                &sorted(expected.clone()),
                &format!("{name}: {what}: {at}"),
            );
        }
        assert_eq!(
            json!(answered[expected.len()..]),
            json!([]),
            "{name}: {what}: too many"
        );
    }
}

fn pretty_eq(update: &Value, expected: &Value, what: &str) {
    assert!(
        update == expected,
        "{what}\nRust:\n{update:#}\nTypeScript:\n{expected:#}"
    );
}

#[test]
fn greeting() {
    replay::<samples::greeting::Greeting>("greeting");
}

#[test]
fn tags() {
    replay::<samples::tags::Tags>("tags");
}

#[test]
fn importer() {
    replay::<samples::importer::Importer>("importer");
}

#[test]
fn remarks() {
    replay::<samples::remarks::Remarks>("remarks");
}

#[test]
fn reader() {
    replay::<samples::reader::Reader>("reader");
}

#[test]
fn draft() {
    replay::<samples::draft::Draft>("draft");
}

#[test]
fn rename() {
    replay::<samples::rename::Rename>("rename");
}

#[test]
fn duplicates() {
    replay::<samples::duplicates::Duplicates>("duplicates");
}

#[test]
fn contacts() {
    replay::<samples::contacts::Contacts>("contacts");
}

#[test]
fn hard_cases() {
    replay::<samples::hard_cases::HardCases>("hard-cases");
}

#[test]
fn health() {
    replay::<samples::health::Health>("health");
}

#[test]
fn loose_parts() {
    replay::<samples::loose_parts::LooseParts>("loose-parts");
}

#[test]
fn shortcuts() {
    replay::<samples::shortcuts::Pages>("shortcuts");
}

#[test]
fn shelf() {
    replay::<samples::shelf::Shelf>("shelf");
}
