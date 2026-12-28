//! What fdash gives a screen: its store and settings, tasks, files, and what the user interface does for it.
use std::cell::RefCell;
use std::rc::Rc;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use super::definition::Screen;
use super::error::Result;
use super::file::{File, FilePath};
use super::session::{
    Aside, Due, Job, Kept, Listeners, Once, PlanState, Shared, SharedCell, Task, call, cancel,
    drawn_after,
};
use super::work::{Handled, Work};
use crate::OpenFile;
use crate::log::LogLevel;

/// In `open` and in work. A clone is the same screen. The state is only borrowed inside `update`, never while something is awaited, as
/// the user goes on meanwhile.
pub struct Cx<S> {
    /// Nothing until `open` has ended, and after the screen was closed.
    pub(crate) state: Rc<RefCell<Option<S>>>,
    pub(crate) shared: SharedCell,
    pub(crate) listeners: Rc<RefCell<Listeners<S>>>,
}

impl<S> Clone for Cx<S> {
    fn clone(&self) -> Self {
        Self {
            state: Rc::clone(&self.state),
            shared: Rc::clone(&self.shared),
            listeners: Rc::clone(&self.listeners),
        }
    }
}

fn says<const N: usize>(all: [(&str, Value); N]) -> Map<String, Value> {
    let some = all.into_iter().filter(|(_, value)| !value.is_null());
    some.map(|(name, value)| (name.to_owned(), value)).collect()
}

impl<S: 'static> Cx<S> {
    /// Reads and changes the state; the view is drawn after it.
    ///
    /// # Panics
    ///
    /// In `open`, where the state is what `open` answers, and inside another `update` or a handler, which have the state already.
    #[expect(
        clippy::expect_used,
        clippy::panic,
        reason = "a mistake of the author that no user can put right; the README says where it may stand"
    )]
    pub fn update<T>(&self, change: impl FnOnce(&mut S) -> T) -> T {
        self.shared.borrow_mut().redraw_soon();
        let Ok(mut state) = self.state.try_borrow_mut() else {
            panic!(
                "cx.update stands in another cx.update or in a handler, which has the state already"
            );
        };
        change(
            state
                .as_mut()
                .expect("cx.update stands in `open`, which answers the state"),
        )
    }
}

impl<S: Screen> Cx<S> {
    /// What was marked when the screen was opened, else the item under the cursor. `None` when fdash does not know it any more: it
    /// forgets the files when it is started again.
    pub fn files(&self) -> Option<Vec<File>> {
        self.shared.borrow().files.clone()
    }

    /// The language of fdash, such as `en`.
    pub fn locale(&self) -> String {
        self.shared.borrow().locale.clone()
    }

    /// What [`Screen::saved_state`] answered in this tab before the screen was opened again, each field that still fits, and the others
    /// as they begin.
    pub fn saved_state<T: Default + Serialize + DeserializeOwned>(&self) -> T {
        self.read(|shared| &mut shared.saved)
    }

    /// What [`Screen::remember`] answered whenever the user had this screen open, each field that still fits, and the others as they
    /// begin.
    pub fn remembered<T: Default + Serialize + DeserializeOwned>(&self) -> T {
        self.read(|shared| &mut shared.remembered)
    }

    fn read<T: Default + Serialize + DeserializeOwned>(
        &self,
        of: fn(&mut Shared) -> &mut Kept,
    ) -> T {
        let read = of(&mut self.shared.borrow_mut()).read();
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
        Kv(Rc::clone(&self.shared))
    }

    /// The plugin's settings, secrets included; a field that was never saved has the default of the manifest.
    pub async fn settings<T: DeserializeOwned>(&self) -> Result<T> {
        let answer = self.shared.borrow().host.settings();
        Ok(serde_json::from_value(
            drawn_after(&self.shared, answer).await?,
        )?)
    }

    /// Changes the named settings of the plugin and answers all of them, as [`settings`](Self::settings) does. On a phone the values are
    /// for phones, elsewhere for every device where the user set no other. It fails with the code `INVALID_INPUT` for a field that is
    /// not in `contributes.settings`, is secret or does not take the value; nothing changes then. Every open screen and page of the
    /// plugin hears of a change, this one too.
    pub async fn save_settings<T: DeserializeOwned>(&self, values: impl Serialize) -> Result<T> {
        let values = serde_json::to_value(values)?;
        let answer = self.shared.borrow().host.save_settings(values);
        Ok(serde_json::from_value(
            drawn_after(&self.shared, answer).await?,
        )?)
    }

    /// Starts a task of the plugin; `title` is what the job is called.
    pub async fn start_task(&self, task: &str, input: impl Serialize, title: &str) -> Result<Task> {
        let input = serde_json::to_value(input)?;
        // An input of `null` is one too.
        let mut asked = says([("taskId", json!(task)), ("title", json!(title))]);
        asked.insert("input".to_owned(), input);
        let started = call(&self.shared, "startTask", asked).await?;
        let job = started.get("jobId").and_then(Value::as_str);
        Ok(Task::new(job.unwrap_or_default(), title, &self.shared))
    }

    /// Starts a task and waits until it ended well; it fails with the reason when it did not. For a task whose progress the screen need
    /// not show: the jobs bar does, and the button is busy.
    pub async fn run_task(&self, task: &str, input: impl Serialize, title: &str) -> Result {
        self.start_task(task, input, title).await?.done().await
    }

    /// A task that was started before the screen was opened again. When fdash does not know it any more it has ended, with an error that
    /// says so.
    pub fn follow_task(&self, job_id: &str, title: &str) -> Task {
        let mut shared = self.shared.borrow_mut();
        if !shared.jobs.is_known(job_id)
            && let Ok(call) = shared.ask("followTask", says([("jobId", json!(job_id))]))
        {
            shared.asides.insert(call, Aside::Follow(job_id.to_owned()));
        }
        Task::new(job_id, title, &self.shared)
    }

    /// Cancels a task, one of an earlier opening too. The job of a plan is the user's to cancel.
    pub async fn cancel_task(&self, job_id: &str) -> Result {
        cancel(&self.shared, job_id).await
    }

    /// Opens the settings of the plugin for the user.
    pub async fn open_settings(&self) -> Result {
        self.ask("openSettings", says([])).await
    }

    /// Opens the settings of the plugin at one setting.
    pub async fn open_setting(&self, property: &str) -> Result {
        self.ask("openSettings", says([("property", json!(property))]))
            .await
    }

    /// Puts the cursor on a file in the other panel. The plugin has to be allowed to read it.
    pub async fn show_file(&self, path: &FilePath) -> Result {
        self.ask("showFile", says([("path", path.to_core())])).await
    }

    /// Opens a file for reading, as it is now. It needs the capability `files.read` and `permissions.fs` in the manifest.
    pub async fn open_file(&self, path: &FilePath) -> Result<OpenFile> {
        opened(&self.shared, path).await
    }

    /// Opens a file in its viewer.
    pub async fn open_in_viewer(&self, path: &FilePath) -> Result {
        let asked = says([("path", path.to_core()), ("open", json!(true))]);
        self.ask("showFile", asked).await
    }

    /// The user chooses files and folders in fdash; an empty list when they chose none.
    pub async fn choose_files(&self, title: &str) -> Result<Vec<File>> {
        let chosen = call(&self.shared, "chooseFiles", says([("title", json!(title))])).await?;
        let files = chosen.get("files").and_then(Value::as_array);
        Ok(files.into_iter().flatten().filter_map(File::told).collect())
    }

    /// Puts the focus into a field by its label, once, and selects what is in it, so that typing replaces it: a field of the open dialog,
    /// else the first one in the screen. It fails when there is no such field. A user who is not in the screen any more stays where they
    /// are. In a handler: `Self::focus("Find")`.
    pub async fn focus(&self, field: &str) -> Result {
        self.ask("focus", says([("field", json!(field))])).await
    }

    /// Closes the tab.
    pub async fn close(&self) -> Result {
        self.ask("close", says([])).await
    }

    async fn ask(&self, name: &str, asked: Map<String, Value>) -> Result {
        call(&self.shared, name, asked).await.map(drop)
    }

    /// Runs something once after a while, not after the screen was closed.
    pub fn after<R: Handled<S>>(&self, ms: u64, run: impl FnOnce(&mut S) -> R + 'static) -> Timer {
        self.later(ms, Box::new(move |state| run(state).into_work()))
    }

    fn later(&self, ms: u64, run: Once<S>) -> Timer {
        let mut listeners = self.listeners.borrow_mut();
        listeners.last_timer += 1;
        let number = listeners.last_timer;
        listeners.timers.insert(number, run);
        self.shared.borrow_mut().timers.once(ms, Due::Own(number));
        Timer(Rc::clone(&self.shared), number)
    }

    /// The user dropped files of a panel onto the screen.
    pub fn on_files_dropped<R: Handled<S>>(
        &self,
        listener: impl Fn(&mut S, Vec<File>) -> R + 'static,
    ) {
        let listener = move |state: &mut S, files| listener(state, files).into_work();
        self.listeners.borrow_mut().files.push(Rc::new(listener));
    }

    /// What becomes of a plan, by its id, that a task of the plugin proposed.
    pub fn on_plan<R: Handled<S>>(
        &self,
        listener: impl Fn(&mut S, String, PlanState) -> R + 'static,
    ) {
        let listener = move |state: &mut S, plan, now| listener(state, plan, now).into_work();
        self.listeners.borrow_mut().plans.push(Rc::new(listener));
    }

    /// All jobs of the plugin, tasks and plans: how they are now, then each change.
    pub fn on_job<R: Handled<S>>(&self, listener: impl Fn(&mut S, Job) -> R + 'static) {
        let listener = Rc::new(move |state: &mut S, job| listener(state, job).into_work());
        self.listeners.borrow_mut().jobs.push(listener.clone());
        for job in self.shared.borrow().jobs.all() {
            let listener = Rc::clone(&listener);
            self.listeners
                .borrow_mut()
                .early
                .push(Box::new(move |state| listener(state, job)));
        }
        self.shared.borrow_mut().redraw_soon();
    }

    /// The settings changed, by the user or by a page or screen of the plugin, on any device; read them again.
    pub fn on_settings_changed<R: Handled<S>>(&self, listener: impl Fn(&mut S) -> R + 'static) {
        let listener = move |state: &mut S| listener(state).into_work();
        self.listeners.borrow_mut().settings.push(Rc::new(listener));
    }

    /// The screen goes; there is no time for work.
    pub fn on_close(&self, listener: impl FnOnce(&mut S) + 'static) {
        self.listeners.borrow_mut().close.push(Box::new(listener));
    }

    /// Never the content of files, and no secrets.
    pub fn log(&self, level: LogLevel, text: &str) {
        let host = Rc::clone(&self.shared.borrow().host);
        host.log(level, text);
    }
}

async fn opened(shared: &SharedCell, path: &FilePath) -> Result<OpenFile> {
    let answer = shared.borrow().host.open_file(path.clone().into());
    drawn_after(shared, answer).await
}

/// What `cx.after` runs later.
pub struct Timer(SharedCell, u64);

impl Timer {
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

/// What only the session does with the state.
impl<S: Screen> Cx<S> {
    pub(crate) fn new(shared: SharedCell) -> Self {
        Self {
            state: Rc::default(),
            shared,
            listeners: Rc::default(),
        }
    }

    pub(crate) fn begin(&self, state: S) {
        self.state.replace(Some(state));
    }

    pub(crate) fn is_open(&self) -> bool {
        self.state.borrow().is_some()
    }

    pub(crate) fn look<T>(&self, at: impl FnOnce(&S) -> T) -> Option<T> {
        self.state.borrow().as_ref().map(at)
    }

    pub(crate) fn change(&self, change: impl FnOnce(&mut S) -> Work<S>) -> Option<Work<S>> {
        self.state.borrow_mut().as_mut().map(change)
    }

    /// Tells what is kept for the next time, as far as it is another one than before.
    pub(crate) fn save(&self) -> Result {
        let state = self.state.borrow();
        let Some(state) = state.as_ref() else {
            return Ok(());
        };
        let mut shared = self.shared.borrow_mut();
        let saved = shared.saved.changed(state.saved_state());
        let saved = saved.and_then(|saved| {
            if let Some(saved) = saved {
                let call =
                    shared.ask("saveState", Map::from_iter([("state".to_owned(), saved)]))?;
                shared.asides.insert(call, Aside::SaveState);
            }
            Ok(())
        });
        let remembered = shared.remembered.changed_fields(state.remember());
        saved.and(remembered.map(remember))
    }

    pub(crate) fn end(&self) {
        let listeners = std::mem::take(&mut *self.listeners.borrow_mut());
        if let Some(mut state) = self.state.take() {
            for listener in listeners.close {
                listener(&mut state);
            }
        }
    }
}

/// The fields of what is remembered that changed. fdash has no place for them yet (step 8a): then they go out here, as a call beside
/// `saveState`.
fn remember(_changed: Option<Map<String, Value>>) {}
