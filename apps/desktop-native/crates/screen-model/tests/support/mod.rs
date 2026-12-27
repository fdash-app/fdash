//! Reads the cases that every user interface has to pass (`packages/contracts/screens`), as web-core's tests do.

#![allow(dead_code, reason = "each test file uses a part")]

use std::fs;
use std::path::PathBuf;

use fdash_contracts::{Contract as _, Json, ScreenUpdate, WireText};
use fdash_screen_model::{AfterEdit, Press};

pub fn folder(name: &str) -> PathBuf {
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    here.join("../../../../packages/contracts/screens")
        .join(name)
}

pub fn file(path: &str) -> Json {
    Json::parse(&fs::read_to_string(folder(path)).unwrap()).unwrap()
}

/// The names and contents of the files of a folder.
pub fn files(name: &str) -> Vec<(String, Json)> {
    let entries = fs::read_dir(folder(name)).unwrap();
    let mut names: Vec<String> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert!(!names.is_empty());
    let files = names.into_iter();
    files
        .map(|one| (one.clone(), file(&format!("{name}/{one}"))))
        .collect()
}

/// Easy looks into JSON.
pub trait Look {
    /// The field, when it is there.
    fn at(&self, name: &str) -> Option<&Json>;
    /// The field, or null.
    fn get(&self, name: &str) -> &Json;
    fn items(&self) -> &[Json];
    fn fields(&self) -> Vec<(WireText, &Json)>;
    fn wire(&self) -> WireText;
    fn text(&self) -> String;
    fn whole(&self) -> i64;
    fn is_true(&self) -> bool;
}

impl Look for Json {
    fn at(&self, name: &str) -> Option<&Json> {
        self.as_object()?.get(name)
    }

    fn get(&self, name: &str) -> &Json {
        self.at(name).unwrap_or(&Json::Null)
    }

    fn items(&self) -> &[Json] {
        match self {
            Json::List(items) => items,
            _ => &[],
        }
    }

    fn fields(&self) -> Vec<(WireText, &Json)> {
        let fields = self.as_object().into_iter().flatten();
        fields.map(|(name, value)| (name.clone(), value)).collect()
    }

    fn wire(&self) -> WireText {
        self.as_text().cloned().unwrap()
    }

    fn text(&self) -> String {
        self.wire().into_string().unwrap()
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "the cases have small numbers"
    )]
    fn whole(&self) -> i64 {
        self.as_number().unwrap() as i64
    }

    fn is_true(&self) -> bool {
        *self == Json::Bool(true)
    }
}

/// `expected` is all there; more may be.
pub fn matches(now: &Json, expected: &Json) -> bool {
    match (now, expected) {
        (Json::Object(_), Json::Object(expected)) => expected
            .iter()
            .all(|(name, value)| matches(now.get(&name.to_string_lossy()), value)),
        (Json::List(now), Json::List(expected)) => {
            now.len() == expected.len()
                && now.iter().zip(expected).all(|(now, one)| matches(now, one))
        }
        _ => now == expected,
    }
}

pub fn update(json: &Json) -> ScreenUpdate {
    ScreenUpdate::parse(json.clone()).unwrap()
}

pub fn press(json: &Json) -> Press {
    Press {
        key: json.get("key").text(),
        ctrl: json.get("ctrl").is_true(),
        shift: json.get("shift").is_true(),
    }
}

pub fn after(how: &Json) -> AfterEdit {
    match how.text().as_str() {
        "enter" => AfterEdit::Enter,
        "tab" => AfterEdit::Tab,
        "backTab" => AfterEdit::BackTab,
        "escape" => AfterEdit::Escape,
        "blur" => AfterEdit::Blur,
        other => panic!("no way to end an edit: {other}"),
    }
}

/// An object of the fields that are there.
pub fn object(fields: impl IntoIterator<Item = (&'static str, Option<Json>)>) -> Json {
    let fields = fields.into_iter();
    Json::Object(
        fields
            .filter_map(|(name, value)| Some((name, value?)))
            .collect(),
    )
}

pub fn number(value: usize) -> Json {
    Json::from(u32::try_from(value).unwrap())
}

pub fn texts<'a>(texts: impl IntoIterator<Item = &'a WireText>) -> Json {
    Json::List(texts.into_iter().cloned().map(Json::from).collect())
}

/// Both say the same; the order of the fields does not matter.
pub fn same(left: &Json, right: &Json) -> bool {
    matches(left, right) && matches(right, left)
}

#[track_caller]
pub fn assert_same(now: &Json, expected: &Json, what: &str) {
    let (now_text, expected_text) = (now.to_text(), expected.to_text());
    assert!(
        same(now, expected),
        "{what}:\n     now {now_text}\nexpected {expected_text}"
    );
}
