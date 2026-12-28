//! The list that the user opened the file of a viewer's screen from, with the file shown now.
use serde_json::{Value, json};

use super::files::TestFiles;
use crate::screen::error::name_of;
use crate::screen::file::{FilePath, display};
use crate::screen::limits::NEIGHBOURS;
use crate::screen::wire::object;
use crate::types::PluginError;

pub(super) struct ViewerList {
    shown: FilePath,
    /// Nothing: all files of the folder by their names.
    list: Option<Vec<FilePath>>,
    is_asked: bool,
    /// Where the shown file was last. One that left the list keeps its place in it.
    place: usize,
}

fn neighbour(path: &FilePath) -> Value {
    json!({ "path": path.to_core(), "displayName": display(&path.name()) })
}

impl ViewerList {
    pub fn new(shown: &FilePath, list: Option<Vec<FilePath>>) -> Self {
        Self {
            shown: shown.clone(),
            list,
            is_asked: false,
            place: 0,
        }
    }

    /// `file` and `around` of the opening.
    pub fn opening(&mut self, files: &TestFiles) -> [(&'static str, Value); 2] {
        let path = self.shown.to_core();
        let file = match files.stat(&self.shown.0) {
            Ok(entry) => json!({ "path": path, "size": entry.size, "modifiedAt": entry.mtime_ms }),
            Err(PluginError { code, message, .. }) => {
                let problem = json!({ "code": name_of(code), "message": message });
                json!({ "path": path, "problem": problem })
            }
        };
        [("file", file), ("around", object(self.near(files)).into())]
    }

    /// What fdash says after a call of the screen.
    pub fn after(&mut self, call: &Value, files: &TestFiles) -> Option<Value> {
        match call.get("name")?.as_str()? {
            "around" => self.is_asked = true,
            "showing" => self.shown = FilePath::told(call.get("path")?)?,
            _ => return None,
        }
        self.news(files)
    }

    /// The user sees other files now.
    pub fn change(&mut self, list: Vec<FilePath>, files: &TestFiles) -> Option<Value> {
        self.list = Some(list);
        self.news(files)
    }

    fn news(&mut self, files: &TestFiles) -> Option<Value> {
        if !self.is_asked {
            return None;
        }
        let mut message = object(self.near(files));
        message.insert("type".to_owned(), "around".into());
        message.insert("path".to_owned(), self.shown.to_core());
        Some(message.into())
    }

    fn near(&mut self, files: &TestFiles) -> Vec<(&'static str, Value)> {
        let list = self.list.clone();
        let mut all = list.unwrap_or_else(|| files.beside(&self.shown));
        let key = self.shown.key();
        match all.iter().position(|one| one.key() == key) {
            Some(at) => self.place = at,
            None => {
                self.place = self.place.min(all.len());
                all.insert(self.place, self.shown.clone());
            }
        }
        let before = all.iter().take(self.place).rev().take(NEIGHBOURS);
        let after = all.iter().skip(self.place + 1).take(NEIGHBOURS);
        vec![
            ("before", before.map(neighbour).collect()),
            ("after", after.map(neighbour).collect()),
            ("first", all.first().map(neighbour).into()),
            ("last", all.last().map(neighbour).into()),
            ("index", self.place.into()),
            ("count", all.len().into()),
        ]
    }
}
