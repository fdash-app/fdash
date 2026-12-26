//! Reads `shared/vectors.json`: what web-core's rules answered.

#![expect(
    clippy::unwrap_used,
    reason = "tests end where their own setup is wrong"
)]
#![allow(dead_code, reason = "each test file uses a part")]

pub mod core;

use fdash_app_model::{Place, path_dto};
use fdash_contracts::{Contract as _, VfsPathDto};
use fdash_domain::EntryName;
use fdash_json::Json;

/// A JSON value that is easy to look into; what is not there is null.
#[derive(Debug, Clone)]
pub struct Vector(pub Json);

pub fn vectors() -> Vector {
    Vector(Json::parse(include_str!("../../../../shared/vectors.json")).unwrap())
}

impl Vector {
    pub fn get(&self, key: &str) -> Vector {
        let found = self.0.as_object().and_then(|object| object.get(key));
        Vector(found.cloned().unwrap_or_default())
    }

    pub fn text(&self) -> Option<String> {
        self.0
            .as_text()
            .map(|text| text.to_string_lossy().into_owned())
    }

    pub fn number(&self) -> Option<f64> {
        self.0.as_number()
    }

    pub fn is_true(&self) -> bool {
        self.0 == Json::Bool(true)
    }

    pub fn is_null(&self) -> bool {
        self.0 == Json::Null
    }

    pub fn items(&self) -> Vec<Vector> {
        match &self.0 {
            Json::List(items) => items.iter().cloned().map(Vector).collect(),
            _ => Vec::new(),
        }
    }
}

pub fn name_of(text: &str) -> EntryName {
    EntryName::parse(text).unwrap()
}

pub fn place_of(value: &Vector) -> Place {
    if value.is_null() {
        return None;
    }
    let dto = VfsPathDto::parse(value.0.clone()).unwrap();
    Some(path_dto::from_dto(&dto).unwrap())
}

pub fn shared(text: &str) -> Vector {
    Vector(Json::parse(text).unwrap())
}

impl Vector {
    pub fn entries(&self) -> Vec<(String, Vector)> {
        let object = self.0.as_object().into_iter();
        let entries = object.flat_map(|object| object.iter());
        entries
            .map(|(key, value)| (key.to_string_lossy().into_owned(), Vector(value.clone())))
            .collect()
    }
}
