//! What fdash gives a screen: its store and settings, tasks, files, and what the user interface does for it.
use std::any::Any;
use std::marker::PhantomData;
use std::rc::Rc;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use super::definition::Screen;
use super::erased::{AnyCx, Of, typed};
use super::error::{Error, Result};
use super::file::{File, FilePath};
use super::kept_json::Beginnings;
use super::open_file::OpenScreenFile;
use super::session::{
    Aside, Due, Job, Kept, PlanState, REMEMBERED, SAVED, Shared, SharedCell, Task, Work, call,
    cancel, drawn_after,
};
use super::viewer::Viewer;
use super::wire::object;
use super::work::Handled;
use crate::log::LogLevel;

/// In `open` and in work. A clone is the same screen. The state is only borrowed inside `update`, never while something is awaited, as
/// the user goes on meanwhile.
pub struct Cx<S>(AnyCx, Of<S>);

impl<S> Clone for Cx<S> {
    fn clone(&self) -> Self {
        Self::of(self.0.clone())
    }
}

impl<S> Cx<S> {
    pub(crate) fn of(cx: AnyCx) -> Self {
        Self(cx, PhantomData)
    }
}

impl<S: 'static> Cx<S> {
    /// Reads and changes the state; the view is drawn after it.
    ///
    /// # Panics
    ///
    /// In `open`, where the state is what `open` answers, and inside another `update` or a handler, which have the state already.
    pub fn update<T>(&self, change: impl FnOnce(&mut S) -> T) -> T {
        let (mut change, mut answer) = (Some(change), None);
        self.0.update(&mut |state| {
            if let (Some(change), Some(state)) = (change.take(), state.downcast_mut()) {
                answer = Some(change(state));
            }
        });
        #[expect(
            clippy::expect_used,
            reason = "the state of a `Cx<S>` is an `S`, and it was borrowed"
        )]
        answer.expect("a state of another type")
    }
}

impl<S: Screen> Cx<S> {
    /// What was marked when the screen was opened, else the item under the cursor. `None` when fdash does not know it any more: it
    /// forgets the files when it is started again.
    pub fn files(&self) -> Option<Vec<File>> {
        self.0.shared.borrow().files.clone()
    }

    /// The language of fdash, such as `en`.
    pub fn locale(&self) -> String {
        self.0.shared.borrow().locale.clone()
    }

    /// What [`Screen::saved_state`] answered in this tab before the screen was opened again, each field that still fits, and the others
    /// as they begin. It is read in `open`. In a viewer it may hold only [`State`](super::State)s, which begin anew with each file.
    pub fn saved_state<T: Default + Serialize + DeserializeOwned>(&self) -> T {
        let value = self.read(|shared| &mut shared.saved, SAVED);
        let given = {
            let mut shared = self.0.shared.borrow_mut();
            let of_file = shared.viewer.is_there();
            shared.saved.gives(value, of_file)
        };
        given.unwrap_or_else(|error| {
            self.log(
                LogLevel::Error,
                &format!("The state cannot be saved: {error}"),
            );
            T::default()
        })
    }

    /// What [`Screen::remember`] answered whenever the user had this screen open, each field that still fits, and the others as they
    /// begin.
    pub fn remembered<T: Default + Serialize + DeserializeOwned>(&self) -> T {
        let value: T = self.read(|shared| &mut shared.remembered, REMEMBERED);
        // What cannot be written is told when it is kept.
        if let Ok(states) = Beginnings::new(|| serde_json::to_value(&value)) {
            states.belong_to_user();
        }
        value
    }

    fn read<T: Default + Serialize + DeserializeOwned>(
        &self,
        of: fn(&mut Shared) -> &mut Kept,
        work: Work,
    ) -> T {
        let read = {
            let mut shared = self.0.shared.borrow_mut();
            let kept = of(&mut shared);
            kept.work = Some(work);
            kept.read()
        };
        read.unwrap_or_else(|error| {
            self.log(
                LogLevel::Error,
                &format!("What was kept of the screen was not read: {error}"),
            );
            T::default()
        })
    }

    /// The plugin's data of this user.
    pub fn kv(&self) -> Kv {
        Kv(Rc::clone(&self.0.shared))
    }

    /// The plugin's settings, secrets included; a field that was never saved has the default of the manifest.
    pub async fn settings<T: DeserializeOwned>(&self) -> Result<T> {
        let answer = self.0.shared.borrow().host.settings();
        Ok(serde_json::from_value(
            drawn_after(&self.0.shared, answer).await?,
        )?)
    }

    /// Changes the named settings of the plugin and answers all of them, as [`settings`](Self::settings) does. On a phone the values are
    /// for phones, elsewhere for every device where the user set no other. It fails with the code `invalidInput` for a field that is
    /// not in `contributes.settings`, is secret or does not take the value; nothing changes then. Every open screen and page of the
    /// plugin hears of a change, this one too.
    pub async fn save_settings<T: DeserializeOwned>(&self, values: impl Serialize) -> Result<T> {
        let values = serde_json::to_value(values)?;
        let answer = self.0.shared.borrow().host.save_settings(values);
        Ok(serde_json::from_value(
            drawn_after(&self.0.shared, answer).await?,
        )?)
    }

    /// Starts a task of the plugin; `title` is what the job is called.
    pub async fn start_task(&self, task: &str, input: impl Serialize, title: &str) -> Result<Task> {
        let input = serde_json::to_value(input)?;
        // An input of `null` is one too.
        let mut asked = object(vec![("taskId", json!(task)), ("title", json!(title))]);
        asked.insert("input".to_owned(), input);
        let started = call(&self.0.shared, "startTask", asked).await?;
        let job = started.get("jobId").and_then(Value::as_str);
        Ok(Task::new(job.unwrap_or_default(), title, &self.0.shared))
    }

    /// Starts a task and waits until it ended well; it fails with the reason when it did not. For a task whose progress the screen need
    /// not show: the jobs bar does, and the button is busy.
    pub async fn run_task(&self, task: &str, input: impl Serialize, title: &str) -> Result {
        self.start_task(task, input, title).await?.done().await
    }

    /// A task that was started before the screen was opened again. When fdash does not know it any more it has ended, with an error that
    /// says so.
    pub fn follow_task(&self, job_id: &str, title: &str) -> Task {
        let mut shared = self.0.shared.borrow_mut();
        if !shared.jobs.is_known(job_id)
            && let Ok(call) = shared.ask("followTask", object(vec![("jobId", json!(job_id))]))
        {
            shared.asides.push((call, Aside::Follow(job_id.to_owned())));
        }
        Task::new(job_id, title, &self.0.shared)
    }

    /// Cancels a task, one of an earlier opening too. The job of a plan is the user's to cancel.
    pub async fn cancel_task(&self, job_id: &str) -> Result {
        cancel(&self.0.shared, job_id).await
    }

    /// Opens the settings of the plugin for the user.
    pub async fn open_settings(&self) -> Result {
        self.ask("openSettings", Map::new()).await
    }

    /// Opens the settings of the plugin at one setting.
    pub async fn open_setting(&self, property: &str) -> Result {
        self.ask("openSettings", object(vec![("property", json!(property))]))
            .await
    }

    /// Puts the cursor on a file in the other panel. The plugin has to be allowed to read it.
    pub async fn show_file(&self, path: &FilePath) -> Result {
        self.ask("showFile", object(vec![("path", path.to_core())]))
            .await
    }

    /// Opens a file for reading, as it is now. It needs the capability `files.read` and `permissions.fs` in the manifest.
    pub async fn open_file(&self, path: &FilePath) -> Result<OpenScreenFile> {
        OpenScreenFile::at(&self.0.shared, path).await
    }

    /// The file of the screen of a viewer, and its way to others. It fails for a screen that is no viewer's.
    pub fn viewer(&self) -> Result<Viewer> {
        let why = "The screen of a viewer was opened without a file";
        Viewer::of(&self.0.shared).ok_or_else(|| Error::new(why))
    }

    /// Opens a file in its viewer.
    pub async fn open_in_viewer(&self, path: &FilePath) -> Result {
        let asked = object(vec![("path", path.to_core()), ("open", json!(true))]);
        self.ask("showFile", asked).await
    }

    /// The user chooses files and folders in fdash; an empty list when they chose none.
    pub async fn choose_files(&self, title: &str) -> Result<Vec<File>> {
        let chosen = call(
            &self.0.shared,
            "chooseFiles",
            object(vec![("title", json!(title))]),
        )
        .await?;
        let files = chosen.get("files").and_then(Value::as_array);
        Ok(files.into_iter().flatten().filter_map(File::told).collect())
    }

    /// Puts the focus into a field by its key (`ui.key("find").text_field("Find")`), once, and selects what is in it, so that typing
    /// replaces it: a field of the open dialog, else the first one in the screen. It fails when there is no such field. A user who is not
    /// in the screen any more stays where they are. In a handler: `Self::focus("find")`. In `open` it is for the first view.
    pub async fn focus(&self, key: &str) -> Result {
        if !self.0.is_open() {
            self.0.shared.borrow_mut().first_focus = Some(key.to_owned());
            return Ok(());
        }
        self.ask("focus", object(vec![("field", json!(key))])).await
    }

    /// Closes the tab.
    pub async fn close(&self) -> Result {
        self.ask("close", Map::new()).await
    }

    async fn ask(&self, name: &str, asked: Map<String, Value>) -> Result {
        call(&self.0.shared, name, asked).await.map(drop)
    }

    /// Runs something once after a while, not after the screen was closed.
    pub fn after<R: Handled<S>>(&self, ms: u64, run: impl FnOnce(&mut S) -> R + 'static) -> Timer {
        let run = move |state: &mut dyn Any| typed(state, |state| run(state).into_work().0);
        self.0.later(ms, Box::new(run))
    }

    /// The user dropped files of a panel onto the screen.
    pub fn on_files_dropped<R: Handled<S>>(
        &self,
        listener: impl Fn(&mut S, Vec<File>) -> R + 'static,
    ) {
        let listener = move |state: &mut dyn Any, files| {
            typed(state, |state| listener(state, files).into_work().0)
        };
        self.0.listeners.borrow_mut().files.push(Rc::new(listener));
    }

    /// What becomes of a plan, by its id, that a task of the plugin proposed.
    pub fn on_plan<R: Handled<S>>(
        &self,
        listener: impl Fn(&mut S, String, PlanState) -> R + 'static,
    ) {
        let listener = move |state: &mut dyn Any, plan, now| {
            typed(state, |state| listener(state, plan, now).into_work().0)
        };
        self.0.listeners.borrow_mut().plans.push(Rc::new(listener));
    }

    /// All jobs of the plugin, tasks and plans: how they are now, then each change.
    pub fn on_job<R: Handled<S>>(&self, listener: impl Fn(&mut S, Job) -> R + 'static) {
        self.0.on_job(Rc::new(move |state: &mut dyn Any, job| {
            typed(state, |state| listener(state, job).into_work().0)
        }));
    }

    /// The settings changed, by the user or by a page or screen of the plugin, on any device; read them again.
    pub fn on_settings_changed<R: Handled<S>>(&self, listener: impl Fn(&mut S) -> R + 'static) {
        let listener =
            move |state: &mut dyn Any| typed(state, |state| listener(state).into_work().0);
        self.0
            .listeners
            .borrow_mut()
            .settings
            .push(Rc::new(listener));
    }

    /// The screen goes; there is no time for work.
    pub fn on_close(&self, listener: impl FnOnce(&mut S) + 'static) {
        let listener = move |state: &mut dyn Any| {
            if let Some(state) = state.downcast_mut() {
                listener(state);
            }
        };
        self.0.listeners.borrow_mut().close.push(Box::new(listener));
    }

    /// Never the content of files, and no secrets.
    pub fn log(&self, level: LogLevel, text: &str) {
        let host = self.0.shared.borrow().host.clone();
        host.log(level, text);
    }
}

/// What `cx.after` runs later.
pub struct Timer(SharedCell, u64);

impl Timer {
    pub(crate) fn new(shared: &SharedCell, number: u64) -> Self {
        Self(Rc::clone(shared), number)
    }

    /// Takes it back; nothing when it ran already.
    pub fn cancel(self) {
        self.0.borrow_mut().timers.stop(Due::Own(self.1));
    }
}

/// The plugin's data of one user, any JSON under keys.
pub struct Kv(SharedCell);

impl Kv {
    /// `None` when nothing is stored there; it fails when something else is.
    pub async fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let answer = self.0.borrow().host.get(key);
        let stored = drawn_after(&self.0, answer).await?;
        Ok(stored.map(serde_json::from_value).transpose()?)
    }

    pub async fn set(&self, key: &str, value: impl Serialize) -> Result {
        let value = serde_json::to_value(value)?;
        let answer = self.0.borrow().host.set(key, value);
        drawn_after(&self.0, answer).await
    }

    pub async fn delete(&self, key: &str) -> Result {
        let answer = self.0.borrow().host.delete(key);
        drawn_after(&self.0, answer).await
    }

    /// All keys, sorted.
    pub async fn list(&self) -> Result<Vec<String>> {
        let answer = self.0.borrow().host.list(None);
        drawn_after(&self.0, answer).await
    }

    /// The keys that begin with `prefix`, sorted.
    pub async fn list_from(&self, prefix: &str) -> Result<Vec<String>> {
        let answer = self.0.borrow().host.list(Some(prefix));
        drawn_after(&self.0, answer).await
    }
}
