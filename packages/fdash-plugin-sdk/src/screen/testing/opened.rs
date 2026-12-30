//! A screen as the user has it, for tests.
use serde_json::{Map, Value, json};

use super::host::TestHost;
use super::in_table::InTable;
use super::options::Options;
use super::session::TestSession;
use super::shown::{Shown, list};
use super::viewer_list::ViewerList;
use crate::screen::definition::Screen;
use crate::screen::drawing::text;
use crate::screen::error::{Error, Result};
use crate::screen::file::{File, FilePath};
use crate::screen::session::{Job, PlanState};

/// An opened screen. Every action ends when the screen has answered it.
pub struct Opened<S: Screen> {
    session: TestSession<S>,
    options: Options,
    pub(super) shown: Shown,
    calls: Vec<Value>,
    /// How many updates were looked at.
    known: usize,
    settings_heard: u64,
    tasks: usize,
    list: Option<ViewerList>,
}

/// Opens a screen without fdash. A test in which it cannot be opened, or whose first view fails, ends with the reason.
#[track_caller]
pub fn open_screen<S: Screen>(options: Options) -> Opened<S> {
    let host = TestHost::default();
    {
        let mut memory = host.0.borrow_mut();
        memory.kv.extend(options.kv.iter().cloned());
        memory.settings.clone_from(&options.settings);
        for (path, content) in &options.content {
            memory.files.write(path, Some(content.clone()));
        }
    }
    let mut opening = Map::new();
    let locale = options.locale.as_deref().unwrap_or("en");
    opening.insert("locale".to_owned(), locale.into());
    if let Some(files) = &options.files {
        opening.insert("files".to_owned(), files.iter().map(File::tell).collect());
    }
    if let Some(state) = &options.state {
        opening.insert("state".to_owned(), state.clone());
    }
    if !options.remembered.is_empty() {
        opening.insert("remembered".to_owned(), options.remembered.clone().into());
    }
    let list = options.file.as_ref();
    let mut list = list.map(|file| ViewerList::new(file, options.list.clone()));
    if let Some(list) = &mut list {
        for (name, told) in list.opening(&host.0.borrow().files) {
            opening.insert(name.to_owned(), told);
        }
    }
    let mut shown = Shown::default();
    shown.room = options.room;
    let mut screen = Opened {
        session: TestSession::open(host, &opening.into()),
        options,
        shown,
        calls: vec![],
        known: 0,
        settings_heard: 0,
        tasks: 0,
        list,
    };
    screen.pass(30);
    screen
}

impl<S: Screen> Opened<S> {
    /// Answers what the screen asked for and asks for all rows, until nothing happens any more.
    #[track_caller]
    fn settle(&mut self) {
        loop {
            if let Some(error) = self.session.failed() {
                panic!("The screen failed: {error}");
            }
            let updates = {
                let memory = self.session.host.0.borrow();
                memory
                    .updates
                    .get(self.known..)
                    .unwrap_or_default()
                    .to_vec()
            };
            self.known += updates.len();
            for update in &updates {
                self.shown.take(update);
            }
            let calls = updates.iter().flat_map(|update| list(update, "calls"));
            let mut next = vec![];
            for call in calls {
                next.push(self.answer(call));
                let files = &self.session.host.0.borrow().files;
                let told = self.list.as_mut().and_then(|list| list.after(call, files));
                next.extend(told);
            }
            let settings = self.session.host.0.borrow().settings_version;
            if std::mem::replace(&mut self.settings_heard, settings) != settings {
                next.push(json!({ "type": "settings" }));
            }
            let declared = self.options.shortcuts.as_ref();
            if let Some(name) = declared.and_then(|names| self.shown.unknown_shortcut(names)) {
                panic!("The manifest names no shortcut '{name}' for the screen");
            }
            next.extend(self.shown.missing_rows());
            if next.is_empty() {
                return;
            }
            self.session.say(next, 30);
        }
    }

    fn answer(&mut self, call: &Value) -> Value {
        if !matches!(text(call, "name"), "saveState" | "remember") {
            self.calls.push(call.clone());
        }
        let own = self
            .options
            .on_call
            .as_mut()
            .and_then(|answer| answer(call));
        let answer = own.unwrap_or_else(|| self.usual_answer(call));
        let id = call.get("id");
        match answer {
            Ok(result) => json!({ "type": "answer", "call": id, "result": result }),
            Err(error) => {
                let code = error.code().unwrap_or("PLUGIN_ERROR");
                let error = json!({ "code": code, "message": error.message() });
                json!({ "type": "answer", "call": id, "error": error })
            }
        }
    }

    /// What fdash answers to a call.
    fn usual_answer(&mut self, call: &Value) -> Result<Value> {
        let field = text(call, "field");
        Ok(match text(call, "name") {
            "startTask" => {
                self.tasks += 1;
                json!({ "jobId": format!("job-{}", self.tasks) })
            }
            "chooseFiles" => json!({ "files": [] }),
            "followTask" => return Err(Error::new("fdash does not know this task any more")),
            "focus" if !self.shown.has_field(field) => {
                let problem = format!("The screen has no field or text with the key '{field}'");
                return Err(Error::new(problem));
            }
            "remember" => {
                self.remember(call);
                Value::Null
            }
            "textView" => {
                let line = call.pointer("/act/line");
                line.map_or(Value::Null, |line| json!({ "line": line, "lines": line }))
            }
            _ => json!({}),
        })
    }

    /// As fdash does: the values over those there were, and nothing under a name that the screen has not.
    fn remember(&mut self, call: &Value) {
        let remembered = &mut self.options.remembered;
        let values = call.get("values").and_then(Value::as_object);
        for (name, value) in values.into_iter().flatten() {
            remembered.insert(name.clone(), value.clone());
        }
        let names: Vec<_> = list(call, "names").collect();
        remembered.retain(|name, _| names.iter().any(|one| one.as_str() == Some(name)));
    }

    /// Raw messages in one batch, for what the user does before the screen has answered.
    #[cfg(test)]
    #[track_caller]
    pub(crate) fn send(&mut self, messages: impl IntoIterator<Item = Value>, ms: u64) {
        self.session.say(messages, ms);
        self.settle();
    }

    #[cfg(test)]
    #[track_caller]
    pub(crate) fn id(&self, kind: &str, name: &str) -> String {
        text(self.shown.element(kind, name), "id").to_owned()
    }

    #[cfg(test)]
    pub(crate) fn host(&self) -> &TestHost {
        &self.session.host
    }

    #[cfg(test)]
    pub(crate) fn updates(&self) -> Vec<Value> {
        self.session.host.0.borrow().updates.clone()
    }

    #[track_caller]
    pub(crate) fn say(&mut self, message: Value) {
        if let Some(act) = self.shown.act_at(&message) {
            let mut does = act.clone();
            does.as_object_mut().and_then(|does| does.remove("view"));
            self.calls
                .push(json!({ "name": "textView", "id": 0, "view": act.get("view"), "act": does }));
            return;
        }
        self.session.say([message], 30);
        self.settle();
    }

    /// Every text on the screen from the top down, labels and cells too.
    pub fn texts(&self) -> Vec<String> {
        self.shown.texts()
    }

    /// An element as `ScreenElement` of the contracts, by its type and its label, title or text; `""` for the only one of the type.
    #[track_caller]
    pub fn element(&self, kind: &str, name: &str) -> Value {
        self.shown.element(kind, name).clone()
    }

    /// Presses a button; a question before it is answered with yes.
    #[track_caller]
    pub fn press(&mut self, label: &str) {
        self.say(self.shown.press(label));
    }

    /// Types into a field, ticks a check box (`true`), or chooses in a select or a filter by the value of the choice.
    #[track_caller]
    pub fn enter(&mut self, label: &str, value: impl Into<Value>) {
        self.say(json!({ "type": "change", "id": self.shown.field(label), "value": value.into() }));
    }

    /// Enter in a field with `on_submit`.
    #[track_caller]
    pub fn submit(&mut self, label: &str) {
        self.say(json!({ "type": "submit", "id": self.shown.field(label) }));
    }

    /// The user keeps Enter down in a field, and the keyboard says it so many times more, which counts only with `.repeats()`.
    #[track_caller]
    pub fn hold_submit(&mut self, label: &str, more: usize) {
        self.submit(label);
        for _ in 0..more {
            if let Some(again) = self.shown.held_submit(label) {
                self.say(again);
            }
        }
    }

    /// The keys of a shortcut, by its name. The plugin hears nothing of one of a field.
    #[track_caller]
    pub fn shortcut(&mut self, name: &str) {
        if let Some(said) = self.shown.shortcut(name) {
            self.say(said);
        }
    }

    /// The user keeps the keys of a shortcut down, and the keyboard says them so many times more, which counts only with `.repeats()`.
    #[track_caller]
    pub fn hold_shortcut(&mut self, name: &str, more: usize) {
        self.shortcut(name);
        for _ in 0..more {
            if let Some(again) = self.shown.held_shortcut(name) {
                self.say(again);
            }
        }
    }

    /// Chooses a card by its key.
    #[track_caller]
    pub fn open_card(&mut self, label: &str, key: impl ToString) {
        let cards = self.element("cards", label);
        self.say(json!({ "type": "open", "id": cards.get("id"), "row": key.to_string() }));
    }

    /// A table by its label.
    pub fn table(&mut self, label: &str) -> InTable<'_, S> {
        InTable {
            screen: self,
            label: label.to_owned(),
        }
    }

    /// Closes the dialog, the details or the panel with this title; `""` for what is in front.
    #[track_caller]
    pub fn dismiss(&mut self, title: &str) {
        self.say(json!({ "type": "dismiss", "id": self.shown.in_front(title) }));
    }

    /// Moves a border whose place the screen keeps.
    #[track_caller]
    pub fn move_splitter(&mut self, label: &str, percent: f64) {
        self.say(json!({ "type": "change", "id": self.shown.splitter(label), "value": percent }));
    }

    /// The user reads a text of `ui.text_view`: how its view is now, as `ScreenTextNews` of the contracts says it, such as
    /// `json!({ "place": 120, "size": 4000 })`. What is left out is as at the beginning of an empty text; `problem` says why it cannot
    /// be read. `go_to_line` finds every line, unless [`Options::on_call`] answers it.
    #[track_caller]
    pub fn see_text(&mut self, label: &str, news: Value) {
        let mut all = Map::from_iter([
            ("place".to_owned(), 0.into()),
            ("size".to_owned(), 0.into()),
            ("encoding".to_owned(), "utf-8".into()),
        ]);
        all.extend(news.as_object().cloned().unwrap_or_default());
        self.see("textView", label, "news", all);
    }

    /// The user edits the text of `ui.text_edit`: how it is now, as `ScreenTextEditNews` of the contracts says it, such as
    /// `json!({ "isChanged": true, "line": 3 })`. What is left out is as in an empty text that nobody changed; `problem` says why it was not
    /// saved.
    #[track_caller]
    pub fn see_edit(&mut self, label: &str, news: Value) {
        let news = news.as_object().cloned().unwrap_or_default();
        let is_read = news.get("state").and_then(Value::as_str);
        let is_read = is_read.is_some_and(|state| ["readOnly", "tooLarge"].contains(&state));
        let beginning = match is_read {
            true => json!({}),
            false => json!({
                "state": "editing", "encoding": "utf-8", "lineEnd": "lf", "line": 1, "column": 1, "size": 0,
            }),
        };
        let mut all = beginning.as_object().cloned().unwrap_or_default();
        all.extend(news);
        self.see("textEdit", label, "edit", all);
    }

    /// `news` of a view, with the `problem` that the message has beside it.
    #[track_caller]
    fn see(&mut self, element: &str, label: &str, name: &str, mut news: Map<String, Value>) {
        let problem = news.remove("problem");
        let mut message = Map::from_iter([
            ("type".to_owned(), "textView".into()),
            (
                "view".to_owned(),
                self.element(element, label)
                    .get("view")
                    .cloned()
                    .unwrap_or_default(),
            ),
            (name.to_owned(), news.into()),
        ]);
        message.extend(problem.map(|problem| ("problem".to_owned(), problem)));
        self.say(message.into());
    }

    /// The user drops files of a panel onto the screen.
    #[track_caller]
    pub fn drop_files(&mut self, files: impl IntoIterator<Item = File>) {
        let files: Vec<_> = files.into_iter().map(|file| file.tell()).collect();
        self.say(json!({ "type": "files", "files": files }));
    }

    /// What became of a plan that a task proposed.
    #[track_caller]
    pub fn plan(&mut self, plan_id: &str, state: PlanState) {
        self.say(json!({ "type": "plan", "planId": plan_id, "state": state.tell() }));
    }

    /// A job of the plugin changed; the tasks that the screen starts are `job-1`, `job-2` and so on.
    #[track_caller]
    pub fn job(&mut self, job: &Job) {
        self.say(json!({ "type": "job", "job": job.tell() }));
    }

    /// The user changed a setting.
    #[track_caller]
    pub fn change_setting(&mut self, name: &str, value: impl Into<Value>) {
        {
            let mut memory = self.session.host.0.borrow_mut();
            memory.settings.insert(name.to_owned(), value.into());
            memory.settings_version += 1;
        }
        self.settle();
    }

    /// Another program writes a file, a new one too.
    #[track_caller]
    pub fn change_file(&mut self, path: &FilePath, content: impl AsRef<[u8]>) {
        self.write(path, Some(content.as_ref().to_vec()));
    }

    /// Another program removes a file.
    #[track_caller]
    pub fn remove_file(&mut self, path: &FilePath) {
        self.write(path, None);
    }

    /// The user sees other files in the list, or in another order: the screen of a viewer that asked for them hears of it.
    #[track_caller]
    pub fn change_list(&mut self, files: impl IntoIterator<Item = FilePath>) {
        let Some(list) = &mut self.list else {
            panic!("Only a screen that was opened with a file has a list");
        };
        let files = files.into_iter().collect();
        let told = list.change(files, &self.session.host.0.borrow().files);
        if let Some(told) = told {
            self.say(told);
        }
    }

    #[track_caller]
    fn write(&mut self, path: &FilePath, content: Option<Vec<u8>>) {
        self.session.host.0.borrow_mut().files.write(path, content);
        self.pass(30);
    }

    /// Lets the time pass; nothing in a test waits for a real clock.
    #[track_caller]
    pub fn pass(&mut self, ms: u64) {
        self.session.pass(ms);
        self.settle();
    }

    pub fn close(&mut self) {
        self.session.close();
    }

    /// What the screen asked of fdash so far, without what it saves. What a button does with a text by itself (`.does(...)`) is there
    /// too, with the `id` 0.
    pub fn calls(&self) -> &[Value] {
        &self.calls
    }

    /// What it saved last; give it to the next [`Options::state`].
    pub fn state(&self) -> Option<Value> {
        self.session.state().or_else(|| self.options.state.clone())
    }

    /// What fdash remembers of the screen by now; give it to the next [`Options::remembered`].
    pub fn remembered(&self) -> Map<String, Value> {
        self.options.remembered.clone()
    }

    /// What is stored for the user under a key.
    pub fn kv(&self, key: &str) -> Option<Value> {
        self.session.host.0.borrow().kv.get(key).cloned()
    }

    pub fn setting(&self, name: &str) -> Option<Value> {
        self.session.host.0.borrow().settings.get(name).cloned()
    }

    /// What the screen and the SDK wrote to the log, each with its level: `warn A handler of the screen failed: ...`.
    pub fn log(&self) -> Vec<String> {
        self.session.host.0.borrow().log.clone()
    }
}
