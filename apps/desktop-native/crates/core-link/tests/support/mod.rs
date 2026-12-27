//! The app with a real core and no window, in a folder of its own.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use fdash_app_model::{App, CoreReply, Effect, Event, KeyPress, Setup};
use fdash_core_link::{CoreLink, CoreSetup};
use fdash_json::Json;
use jiff::tz::TimeZone;

/// Long enough for a loaded machine; no test waits for it when it passes.
pub const PATIENCE: Duration = Duration::from_secs(20);

pub fn core_executable() -> Option<PathBuf> {
    let built = || {
        let release =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../rust/target/ship/release");
        release.join(format!("fdash-server{}", std::env::consts::EXE_SUFFIX))
    };
    let path = std::env::var_os("FDASH_SERVER").map_or_else(built, PathBuf::from);
    path.is_file().then_some(path)
}

/// The app with a real core and no window.
pub struct Desk {
    pub app: App,
    pub link: CoreLink,
    pub events: Receiver<Event>,
    pub start: Instant,
    /// How often the core said that a folder is as it was.
    pub unchanged: usize,
}

impl Desk {
    pub fn new(folder: &Path, executable: PathBuf) -> Self {
        let media = folder.join("media");
        fs::create_dir_all(media.join("target")).unwrap();
        fs::create_dir_all(folder.join("state")).unwrap();
        fs::write(media.join("a.txt"), "first\nsecond").unwrap();
        let root = Json::from(media.display().to_string()).to_text();
        let config =
            format!("[[roots]]\nid = \"media\"\npath = {root}\n[desktop]\ndrives = false\n");
        fs::write(folder.join("state/fdash.toml"), config).unwrap();
        let (told, events) = channel();
        let setup = CoreSetup {
            executable,
            state_dir: folder.join("state"),
            // The plugins that were built here, for the scans of a text.
            app_dir: repository(),
            home_dir: folder.join("home"),
            node: "node".to_owned(),
            version: "0.0.0".to_owned(),
        };
        let link = CoreLink::start(&setup, move |event| {
            let _ = told.send(event);
        });
        let read = |text: &str| Json::parse(text).unwrap();
        let app = App::new(Setup {
            commands: read(include_str!("../../../../shared/commands.json")),
            texts: read(include_str!("../../../../shared/texts.json")),
            zone: TimeZone::UTC,
            run_id: format!("test-{}", std::process::id()),
            session: None,
        });
        Self {
            app: app.unwrap(),
            link: link.unwrap(),
            events,
            start: Instant::now(),
            unchanged: 0,
        }
    }

    pub fn send(&mut self, event: Event) {
        let now = u64::try_from(self.start.elapsed().as_millis()).unwrap();
        for effect in self.app.handle(event, now) {
            match effect {
                Effect::Call { call, key, request } => self.link.call(call, key, request),
                Effect::Cancel(call) => self.link.cancel(call),
                // Nothing here has a browser.
                Effect::CopyText(_)
                | Effect::OpenLink(_)
                | Effect::SaveSession(_)
                | Effect::PostToPage { .. }
                | Effect::FocusPage(_)
                | Effect::FocusApp => {}
            }
        }
    }

    pub fn keys(&mut self, keys: &[&str]) {
        for key in keys {
            let press = KeyPress {
                code: (*key).to_owned(),
                key: (*key).to_owned(),
                ..KeyPress::default()
            };
            self.send(Event::Key(press));
        }
    }

    pub fn chord(&mut self, code: &str, key: &str) {
        self.send(Event::Key(KeyPress {
            code: code.to_owned(),
            key: key.to_owned(),
            ctrl: true,
            ..KeyPress::default()
        }));
    }

    /// Takes in what the core says until `holds`.
    pub fn until(&mut self, what: &str, holds: impl Fn(&App) -> bool) {
        let end = Instant::now() + PATIENCE;
        while !holds(&self.app) {
            self.take(what, end);
        }
    }

    /// Takes in one thing the core says.
    pub fn take(&mut self, what: &str, end: Instant) {
        let left = end.saturating_duration_since(Instant::now());
        let event = self.events.recv_timeout(left);
        let event = event.unwrap_or_else(|_| panic!("{what}, not {:?}", names(&self.app)));
        if let Event::Disconnected { message } = &event {
            panic!("{what}, not the end: {message}");
        }
        if let Event::Reply { result, .. } = &event {
            self.unchanged += usize::from(*result == Ok(CoreReply::SameEntries));
        }
        self.send(event);
    }
}

pub fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

pub fn names(app: &App) -> Vec<String> {
    app.rows(app.active_side(), 0..100)
        .into_iter()
        .map(|row| row.text)
        .collect()
}

/// A new folder below `.test-tmp/`, never in the system's temporary one.
pub fn folder(name: &str) -> PathBuf {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../.test-tmp");
    let folder = tests.join(format!("native-{name}-{}", std::process::id()));
    let folder = std::path::absolute(folder).unwrap();
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("home")).unwrap();
    folder
}
