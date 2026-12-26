//! What the host of a plugin's page does, as web-core's did in the same cases (`shared/vectors.json`).

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "tests end where their own setup is wrong"
)]

mod support;

use std::collections::{HashMap, HashSet, VecDeque};

use fdash_app_model::Keymap;
use fdash_app_model::image::Extent;
use fdash_app_model::page::{
    AskId, DataCall, FoundJob, Keeper, PAGE_TOKENS, PageAnswer, PageAsk, PageCall, PageHost,
    PageKey, PageKind, PageRights, PageSituation, PageStart, PageStep, RenditionFrame,
    check_view_state, mime_type_of, page_keys, page_settings, page_settings_problem,
    theme_fragment, viewers_for,
};
use fdash_contracts::{
    Contract as _, ErrorBody, FORM_VALUES_SCHEMA, FormValuesDto, FrameFile, FrameJob,
    HostToFrameFilesDroppedFilesItem, HostToFrameInitFilesItem, HostToFrameInitSlot, PluginDto,
    PluginSettingsResponseDto, Wire as _, parse_with,
};
use fdash_json::{Json, Record, from_integer};
use support::{Vector, shared, vectors};

fn pages(name: &str) -> Vector {
    let found = vectors().get("pages").get(name);
    assert!(!found.is_null(), "{name}");
    found
}

fn object<const N: usize>(fields: [(&str, Json); N]) -> Json {
    Json::Object(fields.into_iter().collect::<Record<Json>>())
}

/// The value with its keys in one order, so that two can be compared.
fn sorted(value: &Json) -> Json {
    match value {
        Json::List(items) => Json::List(items.iter().map(sorted).collect()),
        Json::Object(fields) => {
            let mut fields: Vec<_> = fields
                .iter()
                .map(|(key, value)| (key.clone(), sorted(value)))
                .collect();
            fields.sort_by(|(a, _), (b, _)| a.cmp(b));
            Json::Object(fields.into_iter().collect())
        }
        other => other.clone(),
    }
}

/// A value of a case, its long texts and deep lists made (`tools/page-messages.mjs`).
fn written(value: &Json) -> Json {
    let Json::Object(fields) = value else {
        return match value {
            Json::List(items) => Json::List(items.iter().map(written).collect()),
            other => other.clone(),
        };
    };
    if let Some(length) = fields.get("$text").and_then(Json::as_number) {
        return Json::from("x".repeat(whole(length)));
    }
    if let Some(levels) = fields.get("$nested").and_then(Json::as_number) {
        return (0..whole(levels)).fold(Json::from(1), |inner, _| Json::List(vec![inner]));
    }
    let fields = fields.iter();
    Json::Object(
        fields
            .map(|(key, value)| (key.clone(), written(value)))
            .collect(),
    )
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "small whole numbers of the cases"
)]
fn whole(number: f64) -> usize {
    number as usize
}

fn number(value: u64) -> Json {
    Json::Number(from_integer(i64::try_from(value).unwrap()))
}

fn list<T: fdash_contracts::Contract>(value: &Vector) -> Vec<T> {
    let items = value.items().into_iter();
    items.map(|item| T::parse(item.0).unwrap()).collect()
}

/// A page host with everything it does written down, and the core of the cases behind it.
struct Recorder {
    host: PageHost,
    held: HashSet<String>,
    answers: HashMap<String, Json>,
    waiting: VecDeque<(String, AskId)>,
    posted: Vec<Json>,
    calls: Vec<Json>,
    keys: Vec<Json>,
    left: u32,
}

const TOKEN: &str = "page-token-0123456789abcdef";
const FILE: &str =
    r#"{"path":{"rootId":"media","segments":["a.txt"]},"displayName":"a.txt","size":5}"#;
const URL: &str = r#"{"ok":true,"value":{"url":"https://files/api/v1/fs/cap?token=a.b","expiresInSeconds":3600}}"#;
/// What the core answers when a case says nothing else.
const ANSWERS: [(&str, &str); 10] = [
    (
        "listDirectory",
        r#"{"ok":true,"value":{"path":{"rootId":"media","segments":["a.txt"]},"entries":[],"complete":true}}"#,
    ),
    ("stat", r#"{"ok":true,"value":{"bogus":true}}"#),
    ("fileUrl", URL),
    ("textUrl", URL),
    ("rendition", r#"{"ok":true,"value":{}}"#),
    ("settings", r#"{"ok":true,"value":{"size":"auto"}}"#),
    ("saveSettings", r#"{"ok":true,"value":{"size":"small"}}"#),
    ("startTask", r#"{"ok":true,"value":{"jobId":"job-1"}}"#),
    ("data.get", r#"{"ok":true,"value":{"value":1}}"#),
    ("data.list", r#"{"ok":true,"value":{"keys":["a"]}}"#),
];

fn situation(value: &Vector) -> PageSituation {
    assert_eq!(value.get("device").text().as_deref(), Some("computer"));
    let keys = value.get("appKeys").items();
    PageSituation {
        locale: value.get("locale").text().unwrap(),
        app_keys: keys.iter().map(|key| key.text().unwrap()).collect(),
        is_shown: value.get("shown").is_true(),
    }
}

fn theme(value: &Vector) -> Vec<(String, String)> {
    let tokens = value.entries().into_iter();
    tokens
        .map(|(name, value)| (name, value.text().unwrap()))
        .collect()
}

fn answer_of(value: &Json) -> PageAnswer {
    let value = Vector(value.clone());
    if value.get("ok").is_true() {
        Ok(value.get("value").0)
    } else {
        Err(ErrorBody::parse(value.get("error").0).unwrap())
    }
}

fn found_job(value: &Json) -> FoundJob {
    match Vector(value.clone()).text().as_deref() {
        Some("gone") => FoundJob::Gone,
        Some(_) => FoundJob::Unknown,
        None => FoundJob::Job(FrameJob::parse(value.clone()).unwrap()),
    }
}

/// A call as the cases have it: its name and what it was given.
fn call_text(call: &PageCall) -> (&'static str, Vec<Json>) {
    let text = |text: &fdash_json::WireText| Json::Text(text.clone());
    match call {
        PageCall::Core(ask) => ask_text(ask),
        PageCall::Settings => ("settings", vec![]),
        PageCall::SaveSettings(values) => ("saveSettings", vec![values.to_json()]),
        PageCall::SaveState { path, state } => {
            let path = path.as_ref().map_or(Json::Null, |path| path.to_json());
            ("saveState", vec![path, state.clone()])
        }
        PageCall::InvokeCommand(id) => ("invokeCommand", vec![text(id)]),
        PageCall::OpenPath(path) => ("openPath", vec![path.to_json()]),
        PageCall::ShowMessage { level, text: said } => {
            ("showMessage", vec![Json::from(level.as_str()), text(said)])
        }
        PageCall::Showing(path) => ("showing", vec![path.to_json()]),
    }
}

fn ask_text(ask: &PageAsk) -> (&'static str, Vec<Json>) {
    let text = |text: &fdash_json::WireText| Json::Text(text.clone());
    let or_null = |text: &Option<fdash_json::WireText>| text.clone().map_or(Json::Null, Json::Text);
    match ask {
        PageAsk::ListDirectory { path, cursor } => {
            ("listDirectory", vec![path.to_json(), or_null(cursor)])
        }
        PageAsk::Stat(path) => ("stat", vec![path.to_json()]),
        PageAsk::FileUrl(path) => ("fileUrl", vec![path.to_json()]),
        PageAsk::TextUrl(path) => ("textUrl", vec![path.to_json()]),
        PageAsk::Rendition {
            path,
            edge,
            with_facts,
        } => {
            let facts = Json::Bool(*with_facts);
            ("rendition", vec![path.to_json(), number(*edge), facts])
        }
        PageAsk::StartTask {
            task_id,
            input,
            title,
        } => {
            let title = title.iter().map(|title| ("title", text(title)));
            let task = [("taskId", text(task_id)), ("input", input.clone())];
            let task = task.into_iter().chain(title).collect::<Record<Json>>();
            ("startTask", vec![Json::Object(task)])
        }
        PageAsk::CancelTask(id) => ("cancelTask", vec![Json::from(id.as_str())]),
        PageAsk::Data(DataCall::Get(key)) => ("data.get", vec![text(key)]),
        PageAsk::Data(DataCall::Set(key, value)) => ("data.set", vec![text(key), value.clone()]),
        PageAsk::Data(DataCall::Delete(key)) => ("data.delete", vec![text(key)]),
        PageAsk::Data(DataCall::List(prefix)) => ("data.list", vec![or_null(prefix)]),
        PageAsk::FindJob(id) => ("findJob", vec![Json::from(id.as_str())]),
    }
}

impl Recorder {
    fn new(page: &Vector) -> Self {
        let start = page.get("start");
        let own = |name: &str, default: &str| {
            let own = start.get(name);
            if own.is_null() { shared(default) } else { own }
        };
        let file = match page.0.as_object().and_then(|page| page.get("file")) {
            None => Some(shared(FILE).0),
            Some(Json::Null) => None,
            Some(file) => Some(file.clone()),
        };
        let slot = page.get("slot").text();
        let files = page.get("files");
        let state = page.0.as_object().and_then(|page| page.get("state"));
        let size = page.get("renditionFrame");
        let frame = size.get("width").number().map(|width| RenditionFrame {
            size: Extent::new(width, size.get("height").number().unwrap()),
            pixel_ratio: size.get("devicePixelRatio").number().unwrap(),
        });
        let mut answers: HashMap<String, Json> = ANSWERS
            .into_iter()
            .map(|(name, answer)| (name.to_owned(), shared(answer).0))
            .collect();
        let own_answers = page.get("answers").entries().into_iter();
        answers.extend(own_answers.map(|(name, answer)| (name, answer.0)));
        let reads_files = page.get("readsFiles");
        let host = PageHost::new(
            PageStart {
                plugin_id: own("pluginId", r#""text-viewer""#).text().unwrap(),
                slot: if slot.as_deref() == Some("tab") {
                    HostToFrameInitSlot::Tab
                } else {
                    HostToFrameInitSlot::Viewer
                },
                token: TOKEN.to_owned(),
                theme: theme(&own("theme", r##"{"--fd-bg":"#fff"}"##)),
                situation: situation(&Vector(object([
                    ("locale", own("locale", r#""en""#).0),
                    ("appKeys", own("appKeys", r#"["Escape","F3"]"#).0),
                    ("device", own("device", r#""computer""#).0),
                    ("shown", own("shown", "true").0),
                ]))),
                file: file.map(|file| FrameFile::parse(file).unwrap()),
                files: (!files.is_null()).then(|| list::<HostToFrameInitFilesItem>(&files)),
                state: state.cloned(),
            },
            PageRights {
                reads_files: reads_files.is_null() || reads_files.is_true(),
                uses_settings: page.get("usesSettings").is_true(),
                runs_tasks: page.get("runsTasks").is_true(),
            },
            frame,
        );
        let held = page.get("hold").items().into_iter();
        Self {
            host,
            held: held.map(|name| name.text().unwrap()).collect(),
            answers,
            waiting: VecDeque::new(),
            posted: Vec::new(),
            calls: Vec::new(),
            keys: Vec::new(),
            left: 0,
        }
    }

    fn answer(&mut self, name: &str, ask: AskId, answer: &Json) {
        if name == "findJob" {
            self.host.job_found(ask, found_job(answer));
        } else {
            self.host.answered(ask, answer_of(answer));
        }
    }

    fn take(&mut self, step: PageStep) {
        match step {
            PageStep::Post(message) => self.posted.push(message.to_json()),
            PageStep::Key(chord) => self.keys.push(Json::from(chord)),
            PageStep::FocusLeaves => self.left += 1,
            PageStep::Ask { ask, call } => {
                let (name, given) = call_text(&call);
                self.calls.push(Json::List(
                    std::iter::once(Json::from(name)).chain(given).collect(),
                ));
                if self.held.contains(name) {
                    self.waiting.push_back((name.to_owned(), ask));
                    return;
                }
                let done = || shared(r#"{"ok":true,"value":null}"#).0;
                let answer = self.answers.get(name).cloned().unwrap_or_else(done);
                self.answer(name, ask, &answer);
            }
        }
    }

    fn act(&mut self, kind: &str, value: &Vector) {
        match kind {
            "receive" => self.host.receive(written(&value.0)),
            "context" => {
                let settings = value.get("settings");
                let settings = (!settings.is_null()).then_some(settings.0);
                let settings = settings.and_then(|values| {
                    parse_with::<FormValuesDto>(&FORM_VALUES_SCHEMA, values).ok()
                });
                self.host.context_changed(situation(value), settings);
            }
            "jobs" => self.host.jobs_changed(list::<FrameJob>(value)),
            "dropped" => {
                let files = list::<HostToFrameFilesDroppedFilesItem>(value);
                self.host.files_dropped(files);
            }
            "theme" => self.host.theme(theme(value)),
            "focus" => self.host.focus_entered(),
            "close" => self.host.close(),
            "answer" => {
                let name = value.get("call").text().unwrap();
                let at = self
                    .waiting
                    .iter()
                    .position(|(waiting, _)| *waiting == name);
                let (_, ask) = self.waiting.remove(at.unwrap()).unwrap();
                self.answer(&name, ask, &value.get("answer").0);
            }
            other => panic!("no step {other}"),
        }
    }

    /// Does what follows, and says all that was done.
    fn out(&mut self) -> Json {
        loop {
            let steps = self.host.take_steps();
            if steps.is_empty() {
                break;
            }
            for step in steps {
                self.take(step);
            }
        }
        object([
            ("posted", Json::List(std::mem::take(&mut self.posted))),
            ("calls", Json::List(std::mem::take(&mut self.calls))),
            ("keys", Json::List(std::mem::take(&mut self.keys))),
            ("left", Json::from(std::mem::take(&mut self.left))),
            ("started", Json::Bool(self.host.has_started())),
            ("closed", Json::Bool(self.host.is_closed())),
        ])
    }
}

#[track_caller]
fn assert_same(done: &Json, expected: &Vector, about: &str) {
    let texts = (sorted(done).to_text(), sorted(&expected.0).to_text());
    assert_eq!(texts.0, texts.1, "{about}");
}

#[test]
fn a_page_is_served_as_in_the_web_app() {
    let cases = pages("host").items();
    assert!(cases.len() > 30);
    for case in cases {
        let name = case.get("name").text().unwrap();
        let mut recorder = Recorder::new(&case.get("page"));
        assert_same(&recorder.out(), &case.get("first"), &name);
        for step in case.get("steps").items() {
            let [kind, value] = {
                let mut parts = step.get("do").items();
                parts.resize(2, Vector(Json::Null));
                <[Vector; 2]>::try_from(parts).unwrap()
            };
            recorder.act(&kind.text().unwrap(), &value);
            let about = format!("{name}: {:.300}", step.get("do").0.to_text());
            assert_same(&recorder.out(), &step.get("out"), &about);
        }
    }
}

#[test]
fn the_same_keys_stay_with_the_app() {
    let defaults = shared(include_str!("../../../shared/commands.json"));
    let defaults = defaults.get("keymap");
    let chords = |keys: &Vector| -> Vec<String> {
        let keys = keys.items().into_iter();
        keys.map(|chord| chord.text().unwrap()).collect()
    };
    let bindings = defaults.entries().into_iter();
    let mut keymap = Keymap::new(bindings.map(|(command, keys)| (command, chords(&keys))));
    keymap.bind(
        "tab.next".to_owned(),
        &["Ctrl+Tab".to_owned(), "N".to_owned()],
    );
    for case in pages("keys").items() {
        let kind = if case.get("isViewer").is_true() {
            PageKind::Viewer
        } else {
            PageKind::Own
        };
        let keys = page_keys(kind, &keymap, case.get("canFocusOther").is_true());
        let expected: Vec<(String, String)> = case
            .get("keys")
            .items()
            .iter()
            .map(|pair| {
                let [chord, command] = <[Vector; 2]>::try_from(pair.items()).unwrap();
                (chord.text().unwrap(), command.text().unwrap())
            })
            .collect();
        assert_eq!(keys, expected, "{kind:?}");
    }
}

#[test]
fn the_same_pages_stay_loaded() {
    let key = |value: &Vector| PageKey {
        tab: value.get("tabId").text().unwrap(),
        page: value.get("page").text().unwrap(),
    };
    let mut keeper = Keeper::new(1);
    for (at, turn) in pages("kept").items().iter().enumerate() {
        let event = turn.get("event");
        if event.get("type").text().as_deref() == Some("retry") {
            keeper.retry(&event.get("tabId").text().unwrap());
        } else {
            let keys =
                |name: &str| -> Vec<PageKey> { event.get(name).items().iter().map(key).collect() };
            keeper.tabs(&keys("shown"), &keys("open"));
        }
        let kept: Vec<_> = keeper
            .frames()
            .iter()
            .map(|frame| {
                (
                    from_integer(i64::try_from(frame.id).unwrap()),
                    frame.key.clone(),
                    frame.is_visible,
                )
            })
            .collect();
        let expected: Vec<_> = turn
            .get("frames")
            .items()
            .iter()
            .map(|frame| {
                let id = frame.get("id").number().unwrap();
                (id, key(frame), frame.get("visible").is_true())
            })
            .collect();
        assert_eq!(kept, expected, "turn {at}");
    }
}

#[test]
fn the_same_viewer_opens_a_file() {
    let vectors = pages("viewers");
    let plugins = list::<PluginDto>(&vectors.get("plugins"));
    let choices: HashMap<String, String> = vectors
        .get("choices")
        .entries()
        .into_iter()
        .map(|(extension, id)| (extension, id.text().unwrap()))
        .collect();
    for case in vectors.get("cases").items() {
        let name = case.get("name").text().unwrap();
        let chosen = if case.get("hasChoices").is_true() {
            choices.clone()
        } else {
            HashMap::new()
        };
        let found = viewers_for(&plugins, &name, &chosen);
        let found: Vec<&str> = found.iter().map(|viewer| viewer.id.as_str()).collect();
        let expected = case.get("viewers").items();
        let expected: Vec<_> = expected.iter().map(|id| id.text().unwrap()).collect();
        assert_eq!(found, expected, "{name}, {chosen:?}");
    }
    for pair in pages("mimeTypes").items() {
        let [name, mime_type] = <[Vector; 2]>::try_from(pair.items()).unwrap();
        let name = name.text().unwrap();
        let found = mime_type_of(&name).map(str::to_owned);
        assert_eq!(found, mime_type.text(), "{name}");
    }
}

#[test]
fn settings_states_and_the_look_are_as_in_the_web_app() {
    let settings = pages("settings");
    let mut stored = settings.get("stored").0.as_object().unwrap().clone();
    let more = [("revision", Json::from(1)), ("secrets", object([]))];
    stored = stored
        .into_iter()
        .chain(more.map(|(name, value)| (name.into(), value)))
        .collect();
    let stored = PluginSettingsResponseDto::parse(Json::Object(stored)).unwrap();
    let values = page_settings(&stored).to_json();
    assert_same(&values, &settings.get("values"), "settings");
    for case in settings.get("problems").items() {
        let values = parse_with(&FORM_VALUES_SCHEMA, case.get("values").0).unwrap();
        let problem = page_settings_problem(&stored.schema, &values);
        assert_eq!(problem, case.get("problem").text());
    }
    for case in pages("states").items() {
        let checked = check_view_state(written(&case.get("state").0));
        assert_eq!(checked.err(), case.get("problem").text(), "{case:?}");
    }
    for pair in pages("fragments").items() {
        let [look, fragment] = <[Vector; 2]>::try_from(pair.items()).unwrap();
        let look = theme(&look);
        let look = look
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()));
        assert_eq!(Some(theme_fragment(look)), fragment.text());
    }
    let tokens = pages("tokens").items();
    let tokens: Vec<_> = tokens.iter().map(|token| token.text().unwrap()).collect();
    assert_eq!(PAGE_TOKENS.to_vec(), tokens);
}
