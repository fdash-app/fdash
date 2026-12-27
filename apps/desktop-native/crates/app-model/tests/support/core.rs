//! A core in memory: folders of names, files of text, and jobs that end at once unless a name is taken.

#![expect(
    clippy::unwrap_used,
    reason = "tests end where their own setup is wrong"
)]
#![allow(dead_code, reason = "each test file uses a part")]

#[path = "images.rs"]
pub mod images;
#[path = "plugins.rs"]
pub mod plugins;
#[path = "texts.rs"]
pub mod texts;

use std::collections::BTreeMap;

use fdash_app_model::{
    App, CoreCall, CoreFailure, CoreReply, CoreRequest, Effect, Event, Exchange, JobChange,
    KeyPress, Setup,
};
use fdash_json::Json;
use jiff::tz::TimeZone;
use plugins::Plugins;
use texts::Contents;

/// Entries by the text of their folder; the name of a folder in it ends with a slash.
pub type Folders = BTreeMap<String, Vec<String>>;

pub struct Desk {
    pub app: App,
    pub now: u64,
    pub folders: Folders,
    pub contents: Contents,
    pub plugins: Plugins,
    pub calls: Vec<CoreCall>,
    pub copied: Option<String>,
    pub session: Option<String>,
    /// Answers are kept back while it is on.
    pub is_slow: bool,
    pub waiting: Vec<Event>,
    pub cancelled: Vec<u64>,
    /// What the pages were told, with their numbers.
    pub posts: Vec<(u64, String)>,
    /// The page with the focus, as the app wished last.
    pub focused: Option<u64>,
}

impl Desk {
    pub fn new(session: Option<String>) -> Self {
        Self::with(session, sample_folders(), Contents::default())
    }

    pub fn with(session: Option<String>, folders: Folders, contents: Contents) -> Self {
        let read = |text: &str| Json::parse(text).unwrap();
        let app = App::new(Setup {
            commands: read(include_str!("../../../../shared/commands.json")),
            texts: read(include_str!("../../../../shared/texts.json")),
            zone: TimeZone::UTC,
            run_id: "test".to_owned(),
            session,
        });
        let mut desk = Self {
            app: app.unwrap(),
            now: 1000,
            folders,
            contents,
            plugins: Plugins::default(),
            posts: Vec::new(),
            focused: None,
            calls: Vec::new(),
            copied: None,
            session: None,
            is_slow: false,
            waiting: Vec::new(),
            cancelled: Vec::new(),
        };
        desk.send(Event::Connected);
        desk
    }

    pub fn send(&mut self, event: Event) {
        let mut events = vec![event];
        while let Some(event) = events.pop() {
            for effect in self.app.handle(event, self.now) {
                match effect {
                    Effect::CopyText(text) => self.copied = Some(text),
                    Effect::SaveSession(text) => self.session = Some(text),
                    Effect::PostToPage { page, message } => self.posts.push((page, message)),
                    Effect::FocusPage(page) => self.focused = Some(page),
                    Effect::FocusApp => self.focused = None,
                    Effect::Cancel(call) => {
                        self.cancelled.push(call);
                        self.waiting.retain(|event| !matches!(event, Event::Reply { call: waiting, .. } if *waiting == call));
                    }
                    Effect::Call { call, key, request } => {
                        self.calls.push(request.clone());
                        let result = match &request {
                            CoreCall::Plugins(ask) => self.plugins.answer(ask, &request, key),
                            _ => answer(&self.folders, &mut self.contents, request, key),
                        };
                        let reply = Event::Reply { call, result };
                        if self.is_slow {
                            self.waiting.push(reply)
                        } else {
                            events.insert(0, reply)
                        }
                    }
                }
            }
        }
    }

    /// Lets time go on, waking the app when it wants to be.
    pub fn wait(&mut self, ms: u64) {
        let end = self.now + ms;
        while let Some(next) = self.app.next_wake().filter(|next| *next <= end) {
            self.now = next.max(self.now + 1).min(end.max(self.now));
            self.send(Event::Tick);
            if self.now >= end {
                break;
            }
        }
        self.now = end;
    }

    pub fn answer_waiting(&mut self) {
        self.is_slow = false;
        for event in std::mem::take(&mut self.waiting) {
            self.send(event);
        }
    }

    /// Presses chords as the keymap writes them, or types a single character.
    pub fn keys(&mut self, chords: &[&str]) {
        for chord in chords {
            self.send(Event::Key(press(chord)));
        }
    }

    pub fn type_text(&mut self, text: &str) {
        self.send(Event::TextEdited(text.to_owned()));
    }
}

/// What the core in memory says to a call.
pub fn answer(
    folders: &Folders,
    contents: &mut Contents,
    request: CoreCall,
    key: String,
) -> Result<CoreReply, CoreFailure> {
    let mut exchange = Exchange::new(request.clone(), key);
    let (query, body) = match exchange.request() {
        CoreRequest::Route { query, body, .. } => (query, body),
        CoreRequest::Content(fdash_app_model::text::ContentRequest { path, query, range }) => {
            let (head, body) = contents.answer(path, &query, range);
            exchange.begin(head);
            // In parts, as they come over a link.
            for part in body.chunks(1000) {
                exchange.take(part);
            }
            return exchange.end(true);
        }
    };
    let json = match request {
        // Not needed here: the app keeps its defaults.
        CoreCall::Settings => return Ok(CoreReply::Done),
        CoreCall::Jobs => r#"{"jobs":[]}"#.to_owned(),
        CoreCall::Roots => root_list(),
        CoreCall::List(_) => {
            let path = query.and_then(|query| query.get("path").cloned()).unwrap();
            let path = path.to_string_lossy().into_owned();
            let Some(names) = folders.get(&path) else {
                return Err(CoreFailure {
                    code: "NOT_FOUND".to_owned(),
                    message: "gone".to_owned(),
                    reason: String::new(),
                });
            };
            listing(&path, names)
        }
        CoreCall::TextToken(path) => contents.token(&path.to_string()),
        CoreCall::TextOptions => contents.options(None),
        CoreCall::SaveTextOption { .. } if contents.is_saving_refused => {
            return Err(CoreFailure::default());
        }
        CoreCall::SaveTextOption { .. } => contents.options(body.as_ref()),
        CoreCall::ImageLevel => contents.images.settings(),
        CoreCall::ImageOffer {
            path,
            edge,
            with_facts,
        } => {
            let offer = contents.images.offer(&path.to_string(), edge, with_facts);
            return exchange.answer(Json::parse(&offer).unwrap()).unwrap();
        }
        CoreCall::Submit { .. } => job("j1", "succeeded", ""),
        // The core has it no more.
        CoreCall::ChangeJob {
            change: JobChange::Remove,
            ..
        } => return Ok(CoreReply::Done),
        CoreCall::ChangeJob { .. } | CoreCall::AnswerJob { .. } => job("j1", "running", ""),
        _ => return Ok(CoreReply::Plan("plan".to_owned())),
    };
    exchange.answer(Json::parse(&json).unwrap()).unwrap()
}

pub fn sample_folders() -> Folders {
    let folder = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
    let folders = [
        (
            "/work",
            folder(&[
                "src/",
                "docs/",
                "readme.md",
                "Notes.txt",
                "photo10.jpg",
                "photo2.jpg",
                ".hidden",
            ]),
        ),
        ("/work/src", folder(&["main.rs", "lib.rs"])),
        ("/work/docs", folder(&[])),
        ("/media", folder(&["music/", "song.mp3"])),
        ("/media/music", folder(&["a.mp3"])),
    ];
    folders
        .into_iter()
        .map(|(path, names)| (path.to_owned(), names))
        .collect()
}

pub fn press(chord: &str) -> KeyPress {
    if chord.chars().count() == 1 {
        return KeyPress {
            key: chord.to_owned(),
            code: code_of(chord),
            ..KeyPress::default()
        };
    }
    let mut parts: Vec<_> = chord.split('+').collect();
    let key = parts.pop().unwrap();
    KeyPress {
        code: if key.len() == 1 {
            code_of(key)
        } else {
            key.to_owned()
        },
        key: key.to_owned(),
        ctrl: parts.contains(&"Ctrl"),
        alt: parts.contains(&"Alt"),
        shift: parts.contains(&"Shift"),
        meta: false,
    }
}

fn code_of(key: &str) -> String {
    match key.chars().next() {
        Some(letter) if letter.is_ascii_alphabetic() => {
            format!("Key{}", letter.to_ascii_uppercase())
        }
        Some(digit) if digit.is_ascii_digit() => format!("Digit{digit}"),
        _ => String::new(),
    }
}

fn path_json(path: &str) -> String {
    let mut names = path.trim_start_matches('/').split('/');
    let root = names.next().unwrap();
    let names: Vec<_> = names.map(|name| format!("{name:?}")).collect();
    format!(r#"{{"rootId":"{root}","segments":[{}]}}"#, names.join(","))
}

fn root_list() -> String {
    let root = |id: &str| {
        let abilities = r#"{"writable":true,"caseSensitive":true,"supportsSymlinks":true,"supportsPosixPermissions":true}"#;
        format!(
            r#"{{"path":{},"label":"{id}","capabilities":{abilities}}}"#,
            path_json(id)
        )
    };
    format!(r#"{{"roots":[{},{}]}}"#, root("work"), root("media"))
}

fn listing(path: &str, names: &[String]) -> String {
    let entry = |name: &String| {
        let kind = if name.ends_with('/') {
            "directory"
        } else {
            "file"
        };
        let name = name.trim_end_matches('/');
        let hidden = name.starts_with('.');
        let at = path_json(&format!("{path}/{name}"));
        format!(
            r#"{{"path":{at},"displayName":"{name}","kind":"{kind}","size":10,"mtimeMs":0,"isHidden":{hidden}}}"#
        )
    };
    let entries: Vec<_> = names.iter().map(entry).collect();
    format!(
        r#"{{"path":{},"entries":[{}],"complete":true}}"#,
        path_json(path),
        entries.join(",")
    )
}

/// A copy job; `more` are further fields, each after a comma.
pub fn job(id: &str, status: &str, more: &str) -> String {
    let label = r#"{"kind":"copy","items":{"names":["a.txt"],"count":1},"target":{"rootId":"work","segments":["dst"]}}"#;
    let progress =
        r#"{"phase":"working","bytesDone":42,"bytesTotal":100,"itemsDone":0,"itemsTotal":1}"#;
    format!(
        r#"{{"id":"{id}","kind":"plan","status":"{status}","label":{label},"progress":{progress},"createdAt":5,"attempt":1{more}}}"#
    )
}
