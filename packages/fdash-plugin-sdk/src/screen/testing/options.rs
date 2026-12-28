//! With what a screen is opened in a test.
use serde_json::{Map, Value};

use crate::screen::error::Result;
use crate::screen::file::{File, FileKind, FilePath};
use crate::types::{PathSegment, VfsPath};

/// Which arrangement of every `ui.by_room` the user has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Room {
    #[default]
    Wide,
    Narrow,
}

type OnCall = Box<dyn FnMut(&Value) -> Option<Result<Value>>>;

/// With what a screen is opened in a test; all of it may be left out.
#[derive(Default)]
pub struct Options {
    pub(super) files: Option<Vec<File>>,
    pub(super) file: Option<FilePath>,
    pub(super) list: Option<Vec<FilePath>>,
    pub(super) content: Vec<(FilePath, Vec<u8>)>,
    pub(super) kv: Vec<(String, Value)>,
    pub(super) settings: Map<String, Value>,
    pub(super) state: Option<Value>,
    pub(super) remembered: Map<String, Value>,
    pub(super) room: Room,
    pub(super) locale: Option<String>,
    pub(super) shortcuts: Option<Vec<String>>,
    pub(super) on_call: Option<OnCall>,
}

impl Options {
    /// What was marked when the screen was opened; [`file`] makes one.
    pub fn files(mut self, files: impl IntoIterator<Item = File>) -> Self {
        self.files = Some(files.into_iter().collect());
        self
    }

    /// A file that `cx.open_file` opens, with what is in it: `.content(&file("media", ["log.txt"]).path, "one line")`. One without it does
    /// not exist. Whether the manifest lets the plugin read files is not checked.
    pub fn content(mut self, path: &FilePath, content: impl AsRef<[u8]>) -> Self {
        self.content.push((path.clone(), content.as_ref().to_vec()));
        self
    }

    /// The file that the screen of a viewer is opened with, one with [`content`](Self::content).
    pub fn file(mut self, path: &FilePath) -> Self {
        self.file = Some(path.clone());
        self
    }

    /// The files that the user sees in the list they opened it from, in that order, for `viewer.around()`. Without it these are all files of
    /// the folder by their names.
    pub fn list(mut self, files: impl IntoIterator<Item = FilePath>) -> Self {
        self.list = Some(files.into_iter().collect());
        self
    }

    /// What the plugin has stored for the user.
    pub fn kv(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.kv.push((key.to_owned(), value.into()));
        self
    }

    /// A setting as the plugin reads it.
    pub fn setting(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.settings.insert(name.to_owned(), value.into());
        self
    }

    /// The [`state`](super::Opened::state) of a screen that was open before.
    pub fn state(mut self, state: Option<Value>) -> Self {
        self.state = state;
        self
    }

    /// What fdash remembers of the screen for the user, by the names of the fields; the [`remembered`](super::Opened::remembered) of a
    /// screen that was open before.
    pub fn remembered(mut self, values: Map<String, Value>) -> Self {
        self.remembered = values;
        self
    }

    pub fn room(mut self, room: Room) -> Self {
        self.room = room;
        self
    }

    /// `en` without it.
    pub fn locale(mut self, locale: &str) -> Self {
        self.locale = Some(locale.to_owned());
        self
    }

    /// The names of the screen's `shortcuts` in the manifest: one that the screen uses and that is not among them ends the test.
    pub fn shortcuts<'a>(mut self, names: impl IntoIterator<Item = &'a str>) -> Self {
        self.shortcuts = Some(names.into_iter().map(str::to_owned).collect());
        self
    }

    /// Answers what the screen asks of fdash, a `ScreenCall` of the contracts (`{ "name": "startTask", ... }`); `None` leaves it to the test
    /// harness, where a task gets a number and waits for [`job`](super::Opened::job), and the user chooses no file.
    pub fn on_call(
        mut self,
        answer: impl FnMut(&Value) -> Option<Result<Value>> + 'static,
    ) -> Self {
        self.on_call = Some(Box::new(answer));
        self
    }
}

/// A file in a root, by its names from the top.
pub fn file<'a>(root: &str, names: impl IntoIterator<Item = &'a str>) -> File {
    let names: Vec<_> = names.into_iter().collect();
    let segments = names
        .iter()
        .map(|name| PathSegment::Text((*name).to_owned()));
    let path = FilePath(VfsPath {
        root_id: root.to_owned(),
        mounts: vec![],
        segments: segments.collect(),
    });
    File {
        key: path.key(),
        path,
        display_name: names.last().copied().unwrap_or(root).to_owned(),
        kind: FileKind::File,
    }
}
