//! The app model and the link against a real core, in a folder of their own. The core is the executable that
//! `FDASH_SERVER` names, else the release build of this repository; without one the test says so and passes.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "tests end where their own setup is wrong"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use fdash_app_model::view::BodyView;
use fdash_app_model::{App, Effect, Event, JobKind, KeyPress, Setup, Side};
use fdash_contracts::RouteName;
use fdash_core_link::{CoreLink, CoreSetup, FileRequest, RouteRequest};
use fdash_json::Json;
use jiff::tz::TimeZone;

/// Long enough for a loaded machine; no test waits for it when it passes.
const PATIENCE: Duration = Duration::from_secs(20);

fn core_executable() -> Option<PathBuf> {
    let built = || {
        let release =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../rust/target/ship/release");
        release.join(format!("fdash-server{}", std::env::consts::EXE_SUFFIX))
    };
    let path = std::env::var_os("FDASH_SERVER").map_or_else(built, PathBuf::from);
    path.is_file().then_some(path)
}

/// The app with a real core and no window.
struct Desk {
    app: App,
    link: CoreLink,
    events: Receiver<Event>,
    start: Instant,
}

impl Desk {
    fn new(folder: &Path, executable: PathBuf) -> Self {
        let media = folder.join("media");
        fs::create_dir_all(media.join("target")).unwrap();
        fs::create_dir_all(folder.join("state")).unwrap();
        fs::write(media.join("a.txt"), "first\nsecond").unwrap();
        let root = Json::from(media.display().to_string()).to_text();
        let config =
            format!("roots:\n  - id: media\n    path: {root}\ndesktop:\n  drives: false\n");
        fs::write(folder.join("state/fdash.yaml"), config).unwrap();
        let (told, events) = channel();
        let setup = CoreSetup {
            executable,
            state_dir: folder.join("state"),
            app_dir: folder.join("app"),
            home_dir: folder.join("home"),
            node: "node".to_owned(),
            version: "0.0.0".to_owned(),
        };
        let link = CoreLink::start(&setup, move |event| {
            let _ = told.send(event);
        });
        let read = |text: &str| Json::parse(text).unwrap();
        let app = App::new(Setup {
            commands: read(include_str!("../../../shared/commands.json")),
            texts: read(include_str!("../../../shared/texts.json")),
            zone: TimeZone::UTC,
            run_id: format!("test-{}", std::process::id()),
            session: None,
        });
        Self {
            app: app.unwrap(),
            link: link.unwrap(),
            events,
            start: Instant::now(),
        }
    }

    fn send(&mut self, event: Event) {
        let now = u64::try_from(self.start.elapsed().as_millis()).unwrap();
        for effect in self.app.handle(event, now) {
            if let Effect::Call { call, key, request } = effect {
                self.link.call(call, key, request);
            }
        }
    }

    fn keys(&mut self, keys: &[&str]) {
        for key in keys {
            let press = KeyPress {
                code: (*key).to_owned(),
                key: (*key).to_owned(),
                ..KeyPress::default()
            };
            self.send(Event::Key(press));
        }
    }

    /// Takes in what the core says until `holds`.
    fn until(&mut self, what: &str, holds: impl Fn(&App) -> bool) {
        let end = Instant::now() + PATIENCE;
        while !holds(&self.app) {
            let left = end.saturating_duration_since(Instant::now());
            let event = self.events.recv_timeout(left);
            let event = event.unwrap_or_else(|_| panic!("{what}, not {:?}", names(&self.app)));
            if let Event::Disconnected { message } = &event {
                panic!("{what}, not the end: {message}");
            }
            self.send(event);
        }
    }
}

fn names(app: &App) -> Vec<String> {
    app.rows(app.active_side(), 0..100)
        .into_iter()
        .map(|row| row.text)
        .collect()
}

/// A new folder below `.test-tmp/`, never in the system's temporary one.
fn folder(name: &str) -> PathBuf {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../.test-tmp");
    let folder = tests.join(format!("native-{name}-{}", std::process::id()));
    let folder = std::path::absolute(folder).unwrap();
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("home")).unwrap();
    folder
}

#[test]
#[expect(clippy::print_stderr, reason = "says that it was skipped")]
fn copies_asks_reads_and_deletes_through_a_real_core() {
    let Some(executable) = core_executable() else {
        eprintln!("skipped: no fdash-server; build it with `pnpm build:rust` or set FDASH_SERVER");
        return;
    };
    let folder = folder("core");
    let mut desk = Desk::new(&folder, executable);
    desk.until("the root", |app| names(app) == ["media"]);
    assert_eq!(desk.app.message(), None);
    desk.keys(&["Enter"]);
    desk.until("the folder", |app| names(app) == ["..", "target", "a.txt"]);

    // Copied into the folder, where the other panel is.
    desk.keys(&["Tab", "Enter"]);
    desk.until("the other panel", |app| names(app).len() == 3);
    desk.keys(&["Enter"]);
    desk.until("the target", |app| names(app) == [".."]);
    desk.keys(&["Tab", "End", "F5"]);
    assert_eq!(
        desk.app
            .dialog()
            .expect("a dialog")
            .field
            .as_ref()
            .unwrap()
            .text,
        "/media/target"
    );
    desk.keys(&["Enter"]);
    desk.until("the copy", |app| {
        app.rows(Side::Right, 0..9)
            .iter()
            .any(|row| row.text == "a.txt")
    });
    assert_eq!(
        fs::read(folder.join("media/target/a.txt")).unwrap(),
        b"first\nsecond"
    );

    // Again: now the job asks.
    fs::write(folder.join("media/a.txt"), "other").unwrap();
    desk.keys(&["F5", "Enter"]);
    desk.until("the question", |app| {
        app.dialog()
            .is_some_and(|dialog| dialog.title == "Item exists")
    });
    desk.send(Event::DialogPressed(2));
    assert_eq!(desk.app.message(), None);
    desk.until("the end", |app| {
        app.job_bar(0).iter().all(|job| job.kind == JobKind::Done)
    });
    assert_eq!(
        fs::read(folder.join("media/target/a.txt")).unwrap(),
        b"other"
    );

    // Its text, in the other panel.
    desk.keys(&["F3"]);
    desk.until("the text", |app| {
        matches!(app.body(Side::Right), BodyView::Text { lines: 1, .. })
    });
    assert_eq!(desk.app.text_lines(Side::Right, 0..1), ["other"]);

    desk.keys(&["Tab", "F8", "Enter"]);
    desk.until("the file gone", |app| names(app) == ["..", "target"]);
    assert!(!folder.join("media/a.txt").exists());
    drop(desk);
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
#[expect(clippy::print_stderr, reason = "says that it was skipped")]
fn answers_what_is_asked_past_the_model() {
    let Some(executable) = core_executable() else {
        eprintln!("skipped: no fdash-server; build it with `pnpm build:rust` or set FDASH_SERVER");
        return;
    };
    let folder = folder("direct");
    let mut desk = Desk::new(&folder, executable);
    desk.until("the root", |app| names(app) == ["media"]);

    let (told, routes) = channel();
    let roots = RouteRequest {
        route: RouteName::ListRoots,
        params: Vec::new(),
        query: Vec::new(),
    };
    desk.link
        .ask(roots, move |answer| told.send(answer).unwrap());
    let answer = routes.recv_timeout(PATIENCE).unwrap().unwrap();
    assert!(answer.to_text().contains("\"media\""));

    let (told, files) = channel();
    for (path, range) in [
        ("/media/a.txt", "bytes=6-"),
        ("/media/none.txt", "bytes=0-"),
    ] {
        let told = told.clone();
        let request = FileRequest {
            method: "GET".to_owned(),
            path: format!("/api/v1/fs/content?path={path}"),
            headers: vec![("range".to_owned(), range.to_owned())],
        };
        desk.link
            .fetch(request, move |answer| told.send(answer).unwrap());
        let answer = files.recv_timeout(PATIENCE).unwrap().unwrap();
        if path.contains("none") {
            assert_eq!(answer.status, 404);
        } else {
            assert_eq!(
                (answer.status, answer.body.as_slice()),
                (206, &b"second"[..])
            );
        }
    }
    drop(desk);
    fs::remove_dir_all(&folder).unwrap();
}
