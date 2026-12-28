//! What an open screen reads and watches (`files.changes`), and when its files are looked at.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use fdash_application::ports::{ByteRange, ByteSource, ExitStatus, PluginHostPool as _, RunScreen};
use fdash_application::screens::{ScreenFiles, ScreenLink, Sight};
use fdash_application::testing::{FakeScreenFiles, Recording, test_path};
use fdash_domain::{DomainError, Entry, VfsPath};
use fdash_json::{Json, JsonObject};

use super::harness::{Hosts, echo, json, object, text, well_behaved};
use crate::fake_process::{FakeProcess, advance, seconds, settle};

/// A plugin with an open screen, whose requests the test makes.
struct Screen {
    host: Arc<FakeProcess>,
    link: Arc<ScreenLink>,
    files: Arc<FakeScreenFiles>,
    call: u64,
    asked: Mutex<u64>,
    answers: Recording<(u64, JsonObject)>,
}

/// The id of the first request of the test.
const FIRST: u64 = 9_000;

async fn screen() -> Screen {
    screen_on(Duration::ZERO).await
}

/// Files on a disk that takes that long to answer, and never for those below `hung-`.
#[derive(Debug)]
struct Slow(Arc<FakeScreenFiles>, Duration);

#[async_trait]
impl ScreenFiles for Slow {
    async fn stat(&self, path: &VfsPath, max_age_ms: i64) -> Result<Entry, DomainError> {
        if path.to_string().contains("hung-") {
            self.0.looks.push(path.clone());
            return std::future::pending().await;
        }
        if !self.1.is_zero() {
            tokio::time::sleep(self.1).await;
        }
        self.0.stat(path, max_age_ms).await
    }

    async fn read(&self, path: &VfsPath, range: ByteRange) -> Result<ByteSource, DomainError> {
        self.0.read(path, range).await
    }
}

async fn screen_on(disk: Duration) -> Screen {
    let answers = Recording::default();
    let heard = answers.clone();
    let calls = Recording::default();
    let started = calls.clone();
    let hosts = Hosts::with(move |host, message| {
        if text(message, "method") == "screens.run" {
            let call = json(object(object(message, "params"), "call"), "id");
            started.push(call.parse::<u64>().expect("an id"));
        } else if let Some(id) = json(message, "id").parse().ok().filter(|id| *id >= FIRST) {
            heard.push((id, message.clone()));
        } else {
            well_behaved(host, message);
        }
    });
    hosts.pool.activate(&echo()).await.expect("it starts");
    let files = Arc::new(FakeScreenFiles::default());
    let link = ScreenLink::new(|_| ()).with_files(Arc::new(Slow(Arc::clone(&files), disk)));
    let link = Arc::new(link);
    let run = RunScreen {
        screen_id: "echo.screen".to_owned(),
        file: None,
        opening: Json::Null,
        link: Arc::clone(&link),
    };
    let host = hosts.host();
    tokio::spawn(async move { drop(hosts.call(run).await) });
    settle().await;
    let call = calls.all().pop().expect("the screen runs");
    Screen {
        host,
        link,
        files,
        call,
        asked: Mutex::new(FIRST),
        answers,
    }
}

fn runtime_path(name: &str) -> String {
    format!(r#"{{"rootId":"media","mounts":[],"segments":[{{"tag":"text","val":"{name}"}}]}}"#)
}

impl Screen {
    /// Answers the id of the request.
    fn ask(&self, method: &str, params: &str) -> u64 {
        let mut asked = self.asked.lock().expect("one test");
        *asked += 1;
        let (id, call) = (*asked, self.call);
        self.host.say(&format!(
            r#"{{"jsonrpc":"2.0","id":{id},"method":"{method}","params":{{"call":{call},{params}}}}}"#
        ));
        id
    }

    fn watch(&self, names: &[&str]) -> u64 {
        let paths: Vec<_> = names.iter().map(|name| runtime_path(name)).collect();
        self.ask(
            "files.changes",
            &format!(r#""paths":[{}]"#, paths.join(",")),
        )
    }

    fn put(&self, name: &str, content: &str, mtime_ms: i64) {
        let path = test_path(&format!("/media/{name}"));
        self.files.put(&path, content, mtime_ms);
    }

    /// The answer to a request: of `files.changes` each file with its size or its problem.
    fn answer(&self, id: u64) -> Option<String> {
        let answers = self.answers.all();
        let (_, answer) = answers.iter().find(|(of, _)| *of == id)?;
        let Some(Json::List(changes)) = answer.get("result") else {
            let what = answer.get("error").or(answer.get("result"))?;
            return Some(what.to_text());
        };
        let of = |change: &Json| {
            let Some(change) = change.as_object() else {
                return change.to_text();
            };
            let path = json(change, "path");
            let name = path.rsplit(r#""val":""#).next().unwrap_or_default();
            let name = name.split('"').next().unwrap_or_default();
            let state = match change.get("problem") {
                Some(problem) => text(problem.as_object().expect("a problem"), "code"),
                None => json(object(change, "entry"), "size"),
            };
            format!("{name}={state}")
        };
        Some(changes.iter().map(of).collect::<Vec<_>>().join(" "))
    }

    fn looks(&self) -> usize {
        self.files.looks.take().len()
    }
}

#[tokio::test(start_paused = true)]
async fn a_watched_file_is_told_at_once_and_then_when_it_is_another() {
    let screen = screen().await;
    screen.link.say_sight(Sight::Seen);
    screen.put("a", "1", 1);
    let first = screen.watch(&["a", "b"]);
    settle().await;
    assert_eq!(screen.answer(first).as_deref(), Some("a=1 b=notFound"));

    let grown = screen.watch(&["a", "b"]);
    advance(seconds(5)).await;
    assert_eq!(screen.answer(grown), None);
    screen.put("a", "22", 1);
    advance(seconds(1)).await;
    assert_eq!(screen.answer(grown).as_deref(), Some("a=2"));

    // It vanishes and comes back, as a log that is rotated; the size is the same, the time is not.
    let gone = screen.watch(&["a", "b"]);
    screen.files.remove(&test_path("/media/a"));
    advance(seconds(1)).await;
    assert_eq!(screen.answer(gone).as_deref(), Some("a=notFound"));
    let back = screen.watch(&["a", "b"]);
    screen.put("a", "33", 2);
    advance(seconds(1)).await;
    assert_eq!(screen.answer(back).as_deref(), Some("a=2"));
}

#[tokio::test(start_paused = true)]
async fn files_are_looked_at_once_a_second_however_often_the_plugin_asks() {
    let screen = screen().await;
    screen.link.say_sight(Sight::Seen);
    screen.put("a", "1", 1);
    screen.watch(&["a"]);
    settle().await;
    screen.looks();
    for time in 2..12 {
        let id = screen.watch(&["a"]);
        screen.put("a", "1", time);
        advance(seconds(1)).await;
        assert_eq!(screen.answer(id).as_deref(), Some("a=1"));
    }
    assert!((9..=11).contains(&screen.looks()));
}

#[tokio::test(start_paused = true)]
async fn nothing_is_looked_at_while_nobody_sees_the_screen() {
    let screen = screen().await;
    screen.link.say_sight(Sight::Hidden);
    screen.put("a", "1", 1);
    let first = screen.watch(&["a"]);
    settle().await;
    // What the screen opens it learns at once.
    assert_eq!(screen.answer(first).as_deref(), Some("a=1"));
    screen.looks();

    let id = screen.watch(&["a"]);
    screen.put("a", "22", 2);
    screen.put("a", "333", 3);
    advance(Duration::from_hours(1)).await;
    assert_eq!((screen.looks(), screen.answer(id)), (0, None));
    screen.link.say_sight(Sight::Seen);
    settle().await;
    assert_eq!(screen.answer(id).as_deref(), Some("a=3"));
    assert_eq!(screen.looks(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_page_that_does_not_say_whether_it_is_seen_has_its_files_looked_at_seldom() {
    let screen = screen().await;
    screen.put("a", "1", 1);
    screen.watch(&["a"]);
    settle().await;
    let id = screen.watch(&["a"]);
    settle().await;
    screen.looks();
    advance(seconds(29)).await;
    assert_eq!(screen.looks(), 0);
    screen.put("a", "22", 2);
    advance(seconds(1)).await;
    assert_eq!(screen.answer(id).as_deref(), Some("a=2"));
}

#[tokio::test(start_paused = true)]
async fn a_new_watch_ends_the_one_before() {
    let screen = screen().await;
    screen.link.say_sight(Sight::Seen);
    screen.put("a", "1", 1);
    screen.put("b", "1", 1);
    screen.watch(&["a"]);
    settle().await;
    let before = screen.watch(&["a"]);
    settle().await;
    let both = screen.watch(&["a", "b"]);
    settle().await;
    assert_eq!(screen.answer(before).as_deref(), Some(""));
    assert_eq!(screen.answer(both).as_deref(), Some("b=1"));
    // Nothing is watched any more, and one that is watched again is new.
    let waiting = screen.watch(&["a", "b"]);
    let none = screen.watch(&[]);
    settle().await;
    assert_eq!(screen.answer(waiting).as_deref(), Some(""));
    assert_eq!(screen.answer(none).as_deref(), Some(""));
    screen.looks();
    advance(seconds(60)).await;
    assert_eq!(screen.looks(), 0);
    let again = screen.watch(&["a"]);
    settle().await;
    assert_eq!(screen.answer(again).as_deref(), Some("a=1"));
}

#[tokio::test(start_paused = true)]
async fn a_closed_screen_ends_its_watch_and_its_reads() {
    let screen = screen().await;
    screen.put("a", "x", 1);
    screen.files.hangs.store(true, Ordering::SeqCst);
    screen.watch(&["a"]);
    settle().await;
    let id = screen.watch(&["a"]);
    let file = format!(r#""file":{{"tag":"path","val":{}}}"#, runtime_path("a"));
    screen.ask("files.readFile", &file);
    settle().await;
    let mut stream = screen.host.take_stream();
    assert!(matches!(stream.next().await, Some(Ok(_))));
    screen.link.close();
    settle().await;
    assert!(
        screen
            .answer(id)
            .is_some_and(|said| said.contains("closed"))
    );
    screen.looks();
    advance(seconds(60)).await;
    assert_eq!(screen.looks(), 0);
}

#[tokio::test(start_paused = true)]
async fn nothing_is_looked_at_for_a_screen_that_ended_by_itself_or_with_its_process() {
    let by_itself = |screen: &Screen| {
        let answer = format!(r#"{{"jsonrpc":"2.0","id":{},"result":null}}"#, screen.call);
        screen.host.say(&answer);
    };
    let with_its_process = |screen: &Screen| screen.host.exit(ExitStatus::Code(3));
    let ends: [&dyn Fn(&Screen); 2] = [&by_itself, &with_its_process];
    for end in ends {
        let screen = screen().await;
        screen.link.say_sight(Sight::Seen);
        screen.put("a", "1", 1);
        screen.watch(&["a"]);
        settle().await;
        screen.watch(&["a"]);
        advance(seconds(2)).await;
        assert_ne!(screen.looks(), 0);
        end(&screen);
        advance(seconds(1)).await;
        assert!(screen.link.is_closed());
        screen.looks();
        for _ in 0..60 {
            advance(seconds(1)).await;
        }
        assert_eq!(screen.looks(), 0);
    }
}

#[tokio::test(start_paused = true)]
async fn a_screen_reads_and_watches_no_more_than_the_limits() {
    let screen = screen().await;
    let many: Vec<_> = (0..33).map(|number| number.to_string()).collect();
    let many: Vec<_> = many.iter().map(String::as_str).collect();
    let refused = screen.watch(&many);
    settle().await;
    let refused = screen.answer(refused).expect("an answer");
    assert!(refused.contains("at most 32 files"), "{refused}");
    // Eight at a time, each told once.
    let mut told = Vec::new();
    while told.len() < 32 {
        let some = screen.watch(&many[..32]);
        settle().await;
        let some = screen.answer(some).expect("news");
        told.extend(some.split(' ').map(str::to_owned));
    }
    told.sort_unstable();
    told.dedup();
    assert_eq!(told.len(), 32);

    screen.put("a", "x", 1);
    screen.files.hangs.store(true, Ordering::SeqCst);
    let file = format!(r#""file":{{"tag":"path","val":{}}}"#, runtime_path("a"));
    let reads: Vec<_> = (0..9)
        .map(|_| screen.ask("files.readFile", &file))
        .collect();
    settle().await;
    let answered = |id: &&u64| screen.answer(**id).is_some();
    assert_eq!(reads.iter().filter(answered).count(), 8);
    // None of them ends.
    advance(seconds(10)).await;
    let last = screen.answer(reads[8]).expect("an answer");
    assert!(last.contains("reads 8 files already"), "{last}");
}

#[tokio::test(start_paused = true)]
async fn a_screen_has_no_folders() {
    let screen = screen().await;
    let id = screen.ask("files.listDir", &format!(r#""path":{}"#, runtime_path("a")));
    settle().await;
    assert!(
        screen
            .answer(id)
            .is_some_and(|said| said.contains("not available here"))
    );
}

#[tokio::test(start_paused = true)]
async fn a_file_that_never_answers_silences_no_other_and_is_not_asked_again() {
    let screen = screen().await;
    screen.link.say_sight(Sight::Seen);
    screen.put("a", "1", 1);
    let first = screen.watch(&["hung-1", "a", "hung-2"]);
    settle().await;
    assert_eq!(screen.answer(first).as_deref(), Some("a=1"));
    for time in 2..10 {
        let id = screen.watch(&["hung-1", "a", "hung-2"]);
        screen.put("a", "22", time);
        advance(seconds(1)).await;
        assert_eq!(screen.answer(id).as_deref(), Some("a=2"));
    }
    let looks = screen.files.looks.take();
    let hung = looks
        .iter()
        .filter(|path| path.to_string().contains("hung-"));
    assert_eq!(hung.count(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_file_that_never_answers_gives_its_place_back_when_it_is_watched_no_more() {
    let screen = screen().await;
    screen.link.say_sight(Sight::Seen);
    for _ in 0..8 {
        screen.watch(&["hung-1"]);
        settle().await;
        screen.watch(&[]);
        settle().await;
    }
    screen.put("a", "1", 1);
    let id = screen.watch(&["a"]);
    settle().await;
    assert_eq!(screen.answer(id).as_deref(), Some("a=1"));
}

/// A root has 16 threads for files. Without these limits one screen would take them all from the user.
#[tokio::test(start_paused = true)]
async fn a_screen_never_waits_for_more_than_twelve_files_that_hang() {
    let screen = screen().await;
    screen.link.say_sight(Sight::Seen);
    for number in 0..50 {
        screen.watch(&[&format!("hung-{number}")]);
        settle().await;
    }
    assert_eq!(screen.looks(), 12);
    let path = format!(r#""path":{}"#, runtime_path("hung-a"));
    let stat = screen.ask("files.stat", &path);
    settle().await;
    advance(seconds(10)).await;
    let refused = screen.answer(stat).expect("an answer");
    assert!(refused.contains("do not answer"), "{refused}");
    assert_eq!(screen.looks(), 0);
}

#[tokio::test(start_paused = true)]
async fn a_look_that_waits_for_the_reads_goes_on_when_they_end() {
    let screen = screen_on(seconds(2)).await;
    screen.link.say_sight(Sight::Seen);
    screen.put("a", "1", 1);
    let path = format!(r#""path":{}"#, runtime_path("a"));
    for _ in 0..8 {
        screen.ask("files.stat", &path);
    }
    let id = screen.watch(&["hung-1", "hung-2", "hung-3", "hung-4", "a"]);
    settle().await;
    assert_eq!(screen.looks(), 4);
    advance(seconds(2)).await;
    assert_eq!((screen.looks(), screen.answer(id)), (8, None));
    advance(seconds(2)).await;
    assert_eq!(screen.answer(id).as_deref(), Some("a=1"));
}

#[tokio::test(start_paused = true)]
async fn more_files_of_a_slow_disk_than_are_looked_at_at_once_all_have_their_turn() {
    let screen = screen_on(seconds(2)).await;
    screen.link.say_sight(Sight::Seen);
    let names: Vec<_> = (0..20).map(|number| format!("f{number}")).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    for name in &names {
        screen.put(name, "1", 1);
    }
    let mut told = Vec::new();
    let mut id = screen.watch(&names);
    // Three rounds of eight looks, with the time the plugin takes to ask again.
    for _ in 0..12 {
        advance(seconds(1)).await;
        if let Some(some) = screen.answer(id) {
            told.extend(some.split(' ').map(str::to_owned));
            id = screen.watch(&names);
        }
    }
    told.sort_unstable();
    told.dedup();
    assert_eq!(told.len(), 20);
}

#[tokio::test(start_paused = true)]
async fn asking_how_a_file_is_counts_with_the_reads() {
    let screen = screen().await;
    let path = format!(r#""path":{}"#, runtime_path("hung-1"));
    for _ in 0..8 {
        screen.ask("files.stat", &path);
    }
    settle().await;
    screen.put("a", "x", 1);
    let file = format!(r#""file":{{"tag":"path","val":{}}}"#, runtime_path("a"));
    let read = screen.ask("files.readFile", &file);
    let stat = screen.ask("files.stat", &path);
    settle().await;
    assert_eq!((screen.answer(read), screen.answer(stat)), (None, None));
    advance(seconds(10)).await;
    for id in [read, stat] {
        let refused = screen.answer(id).expect("an answer");
        assert!(refused.contains("reads 8 files already"), "{refused}");
    }
    assert_eq!(screen.looks(), 8);
}

#[tokio::test(start_paused = true)]
async fn the_text_of_a_file_is_decoded_and_counts_with_the_reads() {
    let screen = screen().await;
    screen.put("a", "\u{feff}á", 1);
    let file = format!(r#""file":{{"tag":"path","val":{}}}"#, runtime_path("a"));
    let read = screen.ask("files.readText", &file);
    // Another thread finds out the encoding, which `settle` does not wait for.
    let answer = loop {
        match screen.answer(read) {
            Some(answer) => break answer,
            None => tokio::task::yield_now().await,
        }
    };
    assert!(answer.contains(r#""encoding":"utf8""#), "{answer}");
    let mut stream = screen.host.take_stream();
    let text = stream.next().await.expect("bytes").expect("no failure");
    assert_eq!(&*text, "á".as_bytes());
    settle().await;

    // Without a mark the encoding of a file whose rest does not come is not known: it answers nothing, and keeps its place.
    screen.put("a", "á", 2);
    screen.files.hangs.store(true, Ordering::SeqCst);
    let first = screen.ask("files.readText", &file);
    for _ in 0..7 {
        screen.ask("files.readFile", &file);
    }
    settle().await;
    let ninth = screen.ask("files.readText", &file);
    settle().await;
    advance(seconds(10)).await;
    let refused = screen.answer(ninth).expect("an answer");
    assert!(refused.contains("reads 8 files already"), "{refused}");
    assert_eq!(screen.answer(first), None);
    screen.link.close();
    settle().await;
    let ended = screen.answer(first).expect("an answer");
    assert!(ended.contains("closed"), "{ended}");
}

#[tokio::test(start_paused = true)]
async fn a_disk_that_has_to_wake_up_holds_up_nothing_else_and_is_asked_less_often() {
    let screen = screen_on(seconds(6)).await;
    screen.link.say_sight(Sight::Seen);
    screen.put("a", "1", 1);
    let first = screen.watch(&["a"]);
    settle().await;
    advance(seconds(5)).await;
    assert_eq!(screen.answer(first), None);
    // What the user does reaches the plugin meanwhile.
    screen.link.send([(1, 7.into())]);
    let next = screen.ask("screen.next", r#""waitMs":0"#);
    settle().await;
    assert_eq!(screen.answer(next).as_deref(), Some("7"));
    advance(seconds(1)).await;
    assert_eq!(screen.answer(first).as_deref(), Some("a=1"));

    screen.watch(&["a"]);
    settle().await;
    screen.looks();
    // A look of six seconds, and six of rest.
    for _ in 0..60 {
        advance(seconds(1)).await;
    }
    assert!((4..=6).contains(&screen.looks()));
}
