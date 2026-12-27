//! The app model and the link against a real core, in a folder of their own. The core is the executable that
//! `FDASH_SERVER` names, else the release build of this repository; without one the test says so and passes.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "tests end where their own setup is wrong"
)]

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use fdash_app_model::image::{Extent, ImageAct, ImageBody, ImageStage, ImageTool};
use fdash_app_model::text::{TextAct, TextBody};
use fdash_app_model::view::{BodyView, TextWords};
use fdash_app_model::{App, CoreReply, Effect, Event, JobKind, KeyPress, Setup, Side};
use fdash_core_link::{CoreLink, CoreSetup, FileRequest};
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
    /// How often the core said that a folder is as it was.
    unchanged: usize,
}

impl Desk {
    fn new(folder: &Path, executable: PathBuf) -> Self {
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
            unchanged: 0,
        }
    }

    fn send(&mut self, event: Event) {
        let now = u64::try_from(self.start.elapsed().as_millis()).unwrap();
        for effect in self.app.handle(event, now) {
            match effect {
                Effect::Call { call, key, request } => self.link.call(call, key, request),
                Effect::Cancel(call) => self.link.cancel(call),
                // Nothing here has a browser.
                Effect::CopyText(_)
                | Effect::SaveSession(_)
                | Effect::PostToPage { .. }
                | Effect::FocusPage(_)
                | Effect::FocusApp => {}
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

    fn chord(&mut self, code: &str, key: &str) {
        self.send(Event::Key(KeyPress {
            code: code.to_owned(),
            key: key.to_owned(),
            ctrl: true,
            ..KeyPress::default()
        }));
    }

    /// Takes in what the core says until `holds`.
    fn until(&mut self, what: &str, holds: impl Fn(&App) -> bool) {
        let end = Instant::now() + PATIENCE;
        while !holds(&self.app) {
            self.take(what, end);
        }
    }

    /// Takes in one thing the core says.
    fn take(&mut self, what: &str, end: Instant) {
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

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

/// The text in the right panel.
fn text_body(app: &App) -> Option<TextBody> {
    match app.body(Side::Right) {
        BodyView::Text(text) => Some(text.body),
        _ => None,
    }
}

fn text_words(app: &App) -> Option<TextWords> {
    match app.body(Side::Right) {
        BodyView::Text(text) => Some(text.words),
        _ => None,
    }
}

/// The image in the right panel.
fn image_body(app: &App) -> Option<ImageBody> {
    match app.body(Side::Right) {
        BodyView::Image(image) => Some(*image),
        _ => None,
    }
}

fn text_rows(app: &App) -> Vec<String> {
    let rows = text_body(app).into_iter().flat_map(|text| text.rows);
    rows.map(|row| row.pieces.into_iter().map(|piece| piece.text).collect())
        .collect()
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
    desk.until("the text", |app| text_rows(app) == ["other"]);

    desk.keys(&["Tab", "F8", "Enter"]);
    desk.until("the file gone", |app| names(app) == ["..", "target"]);
    assert!(!folder.join("media/a.txt").exists());
    drop(desk);
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
#[expect(clippy::print_stderr, reason = "says that it was skipped")]
fn loads_files_past_the_model() {
    let Some(executable) = core_executable() else {
        eprintln!("skipped: no fdash-server; build it with `pnpm build:rust` or set FDASH_SERVER");
        return;
    };
    let folder = folder("direct");
    let mut desk = Desk::new(&folder, executable);
    desk.until("the root", |app| names(app) == ["media"]);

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

/// 40 MiB of numbered lines, far more than the viewer keeps.
const LARGE: u64 = 40 * 1024 * 1024 / 32;

fn large_line(number: u64) -> String {
    format!("{:.<31}", format!("line {number:08} of a file"))
}

#[test]
#[expect(clippy::print_stderr, reason = "says that it was skipped")]
fn reads_counts_and_searches_a_large_text_through_a_real_core() {
    let plugin = repository().join("plugins/text-viewer/dist/ui/index.html");
    let Some(executable) = core_executable().filter(|_| plugin.is_file()) else {
        eprintln!("skipped: no fdash-server, or the text viewer is not built (`pnpm build`)");
        return;
    };
    let folder = folder("text");
    let mut desk = Desk::new(&folder, executable);
    let mut file = std::io::BufWriter::new(fs::File::create(folder.join("media/a.txt")).unwrap());
    for number in 1..=LARGE {
        writeln!(file, "{}", large_line(number)).unwrap();
    }
    file.into_inner().unwrap();
    desk.until("the root", |app| names(app) == ["media"]);
    desk.keys(&["Enter"]);
    desk.until("the folder", |app| names(app).len() == 3);
    desk.keys(&["End", "F3"]);
    desk.until("the text", |app| !text_rows(app).is_empty());
    let act = TextAct::Sized {
        rows: 10.0,
        columns: 60,
    };
    let side = Side::Right;
    desk.send(Event::Text { side, act });
    assert_eq!(text_rows(&desk.app)[0], large_line(1));

    desk.keys(&["End"]);
    desk.until("the end", |app| {
        text_rows(app).last() == Some(&large_line(LARGE))
    });
    // The line in the middle, counted by the core.
    desk.chord("KeyG", "g");
    desk.send(Event::TextEdited("600000".to_owned()));
    desk.keys(&["Enter"]);
    desk.until("the line", |app| {
        text_rows(app).first() == Some(&large_line(600_000))
    });
    desk.chord("KeyF", "f");
    desk.send(Event::TextEdited("LINE 01234567".to_owned()));
    desk.keys(&["Enter"]);
    desk.until("the match", |app| {
        text_rows(app).contains(&large_line(1_234_567))
    });
    desk.until("the count", |app| {
        let panel = text_words(app).and_then(|words| words.panel);
        panel.is_some_and(|panel| panel.outcome == "1 of 1")
    });
    drop(desk);
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
#[expect(clippy::print_stderr, reason = "says that it was skipped")]
fn an_image_comes_as_renditions_of_a_real_core() {
    let plugin = repository().join("plugins/renditions/dist");
    let Some(executable) = core_executable().filter(|_| plugin.is_dir()) else {
        eprintln!("skipped: no fdash-server, or the renditions are not built (`pnpm build`)");
        return;
    };
    let folder = folder("image");
    let mut desk = Desk::new(&folder, executable);
    let icon = repository().join("apps/web/public/icons/icon-monochrome-512.png");
    fs::copy(icon, folder.join("media/b.png")).unwrap();
    desk.until("the root", |app| names(app) == ["media"]);
    desk.keys(&["Enter"]);
    desk.until("the folder", |app| names(app).len() == 4);
    desk.keys(&["End", "F3"]);
    let side = Side::Right;
    let stage = ImageStage {
        size: Extent::new(200.0, 300.0),
        ratio: 1.0,
    };
    let act = ImageAct::Sized(stage);
    desk.send(Event::Image { side, act });
    let awaited = |app: &App| image_body(app).and_then(|image| image.awaited);
    desk.until("the picture", |app| awaited(app).is_some());
    let decoded = |desk: &mut Desk, edge: f64| {
        let number = awaited(&desk.app).unwrap().number;
        let size = Some(Extent::new(edge, edge));
        let act = ImageAct::Decoded { number, size };
        desk.send(Event::Image { side, act });
    };
    decoded(&mut desk, 256.0);
    let image = image_body(&desk.app).unwrap();
    // The core told the size of the image itself.
    assert_eq!(image.zoom, "Fit · 39 %");
    let small = image.drawn.unwrap().picture.bytes;

    let act = ImageAct::Tool(ImageTool::ActualSize);
    desk.send(Event::Image { side, act });
    desk.until("the sharper picture", |app| awaited(app).is_some());
    decoded(&mut desk, 512.0);
    let image = image_body(&desk.app).unwrap();
    assert_eq!((image.zoom.as_str(), image.note), ("100 %", None));
    assert!(image.drawn.unwrap().picture.bytes.0.len() > small.0.len());
    drop(desk);
    fs::remove_dir_all(&folder).unwrap();
}

#[test]
#[expect(clippy::print_stderr, reason = "says that it was skipped")]
fn a_folder_of_several_parts_is_listed_whole() {
    let Some(executable) = core_executable() else {
        eprintln!("skipped: no fdash-server; build it with `pnpm build:rust` or set FDASH_SERVER");
        return;
    };
    let folder = folder("parts");
    let mut desk = Desk::new(&folder, executable);
    let count = 9_000;
    for number in 0..count {
        let name = format!("media/target/{number:05}.txt");
        fs::write(folder.join(name), "").unwrap();
    }
    desk.until("the root", |app| names(app) == ["media"]);
    desk.keys(&["Enter"]);
    desk.until("the folder", |app| names(app).len() == 3);
    desk.keys(&["Down", "Enter"]);
    desk.until("the files", |app| names(app).len() > 3);
    let rows = desk.app.rows(desk.app.active_side(), 0..count + 9);
    assert_eq!(rows.len(), count + 1);
    for (number, row) in rows.iter().skip(1).enumerate() {
        assert_eq!(row.text, format!("{number:05}.txt"));
    }

    // Once more: the core says that nothing changed, until something does.
    assert_eq!(desk.unchanged, 0);
    desk.send(Event::WindowFocused);
    let end = Instant::now() + PATIENCE;
    while desk.unchanged == 0 {
        desk.take("no change", end);
    }
    assert_eq!(names(&desk.app).len(), 100);
    fs::write(folder.join("media/target/new.txt"), "").unwrap();
    desk.send(Event::WindowFocused);
    desk.until("the new file", |app| {
        let last = app.rows(app.active_side(), count + 1..count + 2);
        last.first().is_some_and(|row| row.text == "new.txt")
    });
    assert_eq!(desk.unchanged, 1);
    drop(desk);
    fs::remove_dir_all(&folder).unwrap();
}
