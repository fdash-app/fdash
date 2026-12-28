//! The file that the screen of a viewer shows, and its steps to others.
use std::cell::RefCell;
use std::future::poll_fn;
use std::rc::Rc;
use std::task::Poll;

use serde_json::{Map, Value};

use super::around::AroundFile;
use super::kept::Kept;
use super::open_files::{FileState, Open, OpenFiles, overtake};
use super::shared::{Aside, Shared, SharedCell, drawn_after};
use crate::failure;
use crate::log::LogLevel;
use crate::screen::error::{Error, overtaken, told};
use crate::screen::file::{FilePath, display};
use crate::screen::viewer::{Around, Neighbour};
use crate::screen::wire::object;
use crate::screen::work::LocalFuture;
use crate::types::{Entry, ErrorCode, PluginError};

pub(crate) struct Viewed {
    shown: Rc<Open>,
    around: AroundFile,
    is_asked: bool,
    /// The step on its way.
    step: Option<Step>,
    /// The step that brought the shown file.
    last_step: u64,
    /// The number of the last step asked for.
    steps: u64,
}

struct Step {
    number: u64,
    /// The key of its file.
    key: String,
    /// All who asked for the file wait for this one answer.
    looking: Rc<RefCell<LocalFuture<Result<Entry, PluginError>>>>,
}

pub(crate) type ViewedCell = Rc<RefCell<Viewed>>;

/// What a screen has of a viewer. The code that reads it comes into a plugin with `cx.viewer()` alone.
#[derive(Default)]
pub(crate) enum OfViewer {
    /// The screen is no viewer's.
    #[default]
    Nothing,
    /// `file` and `around` of the opening, until the author asks for them.
    Told(Value, Option<Value>),
    Known(ViewedCell, Hands),
}

#[derive(Clone, Copy)]
pub(crate) struct Hands {
    hear: fn(&ViewedCell, &Value),
    check: fn(&Kept) -> Result<(), Error>,
}

/// What a viewer saves is about one file, so all of it has to begin anew with the next one.
fn check(saved: &Kept) -> Result<(), Error> {
    let Some(plain) = saved.plain()? else {
        return Ok(());
    };
    let what = match plain.place.as_str() {
        "" => "what it saves".to_owned(),
        place => format!("'{place}'"),
    };
    let why = match plain.is_list {
        true => {
            "is a list or a tuple, whose parts have no names. Write a struct with a name for each State"
        }
        false => "is none",
    };
    Err(Error::new(format!(
        "The saved state of a viewer has only States, which begin anew with the next file, but {what} {why}"
    )))
}

impl OfViewer {
    /// `opening`: `ScreenOpening` of the contracts.
    pub fn of(opening: &Value) -> Self {
        match opening.get("file") {
            Some(file) => Self::Told(file.clone(), opening.get("around").cloned()),
            None => Self::Nothing,
        }
    }

    /// Whether the screen was opened for a file.
    pub fn is_there(&self) -> bool {
        !matches!(self, Self::Nothing)
    }

    fn known(&self) -> Option<&ViewedCell> {
        match self {
            Self::Known(viewed, _) => Some(viewed),
            _ => None,
        }
    }

    /// The message `around`.
    pub fn heard(&self, message: &Value) {
        if let Self::Known(viewed, hands) = self {
            (hands.hear)(viewed, message);
        }
    }

    /// Whether the screen, which is open now, saves what a viewer can.
    pub fn check(&self, saved: &Kept) -> Result<(), Error> {
        match self {
            Self::Known(_, hands) => (hands.check)(saved),
            _ => Ok(()),
        }
    }

    /// The screen is over.
    pub fn end(&mut self) {
        if let Some(viewed) = std::mem::take(self).known() {
            viewed.borrow().shown.is_closed.set(true);
        }
    }
}

/// The viewer of the screen, the same one each time. Nothing for a screen that is no viewer's.
pub(crate) fn viewer_of(shared: &SharedCell) -> Option<ViewedCell> {
    let shared = &mut *shared.borrow_mut();
    if let OfViewer::Told(file, around) = &shared.viewer {
        let viewed = Viewed::of(&mut shared.open_files, file, around.as_ref())?;
        let hear = |viewed: &ViewedCell, message: &Value| viewed.borrow_mut().around.heard(message);
        shared.viewer = OfViewer::Known(viewed, Hands { hear, check });
    }
    shared.viewer.known().cloned()
}

impl Viewed {
    /// `file` and `around` of `ScreenOpening` of the contracts.
    fn of(files: &mut OpenFiles, file: &Value, near: Option<&Value>) -> Option<ViewedCell> {
        let path = FilePath::told(file.get("path")?)?;
        let state = FileState {
            size: file.get("size").and_then(Value::as_u64),
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a time in whole milliseconds"
            )]
            modified_at: file
                .get("modifiedAt")
                .and_then(Value::as_f64)
                .map(|at| at as i64),
            problem: file.get("problem").map(told),
        };
        let shown = Open::known(files, &path, path.name(), state);
        let mut around = AroundFile::new(&path, &display(&shown.name));
        if let Some(near) = near {
            around.told(near);
        }
        Some(Rc::new(RefCell::new(Self {
            shown,
            around,
            is_asked: false,
            step: None,
            last_step: 0,
            steps: 0,
        })))
    }

    pub fn shown(&self) -> Rc<Open> {
        Rc::clone(&self.shown)
    }

    fn is_on_its_way(&self, step: u64) -> bool {
        self.step.as_ref().is_some_and(|one| one.number == step)
    }
}

/// The user interface lost what was asked of it, or is another one.
pub(super) fn ask_again(shared: &mut Shared) {
    let is_asked = |viewed: &ViewedCell| viewed.borrow().is_asked;
    if shared.viewer.known().is_some_and(is_asked) {
        tell(shared, "around", Map::new());
    }
}

/// Nobody waits for the answer.
fn tell(shared: &mut Shared, name: &'static str, says: Map<String, Value>) {
    if let Ok(call) = shared.ask(name, says) {
        shared.asides.push((call, Aside::Told(name)));
    }
}

pub(crate) fn around(shared: &SharedCell, viewed: &ViewedCell) -> Around {
    if !std::mem::replace(&mut viewed.borrow_mut().is_asked, true) {
        tell(&mut shared.borrow_mut(), "around", Map::new());
    }
    viewed.borrow().around.now()
}

fn folder(path: &FilePath) -> String {
    let mut folder = path.clone();
    folder.0.segments.pop();
    folder.key()
}

/// Goes to another file. What is asked for first counts at once, so that a second press goes on from there.
pub(crate) async fn show(
    shared: &SharedCell,
    viewed: &ViewedCell,
    to: &Neighbour,
) -> Result<Rc<Open>, PluginError> {
    let key = to.path.key();
    if folder(&to.path) != folder(&viewed.borrow().shown.path) {
        let message = "A viewer shows only files of the folder it was opened in";
        return Err(failure(ErrorCode::PermissionDenied, message));
    }
    shared.borrow_mut().is_step = true;
    let known = {
        let mut viewed = viewed.borrow_mut();
        let known = viewed.step.take_if(|step| step.key == key);
        if known.is_none() {
            viewed.step = None;
            viewed.around.step(to);
            if key == viewed.shown.path.key() {
                let shown = viewed.shown();
                drop(viewed);
                // After a jump nothing is known of the files around this one any more.
                let mut shared = shared.borrow_mut();
                ask_again(&mut shared);
                shared.redraw_soon();
                return Ok(shown);
            }
            viewed.steps += 1;
        }
        known
    };
    let now = known.unwrap_or_else(|| {
        let looking = shared.borrow().host.stat(to.path.clone().into());
        let shared = Rc::clone(shared);
        let looking: LocalFuture<_> = Box::pin(async move { drawn_after(&shared, looking).await });
        Step {
            number: viewed.borrow().steps,
            key,
            looking: Rc::new(RefCell::new(looking)),
        }
    });
    let (step, looking) = (now.number, Rc::clone(&now.looking));
    viewed.borrow_mut().step = Some(now);
    // Every message of the user is followed by a look at all work, so a step that another one overtook ends at once.
    let entry = poll_fn(|context| {
        let is_over = !viewed.borrow().is_on_its_way(step);
        match is_over {
            true => Poll::Ready(None),
            false => looking.borrow_mut().as_mut().poll(context).map(Some),
        }
    });
    let entry = entry.await;
    // It frees its place for the next one.
    drop(looking);
    let Some(entry) = entry else {
        // Somebody asked twice for the same file, and the other one has opened it.
        let viewed = viewed.borrow();
        return match viewed.last_step == step {
            true => Ok(viewed.shown()),
            false => Err(overtaken("Another file was asked for after this one")),
        };
    };
    let file = opened(&mut shared.borrow_mut().open_files, &to.path, entry);
    Ok(step_to(shared, viewed, step, file))
}

/// A file that cannot be opened is open too, and has the reason as its `problem`.
fn opened(files: &mut OpenFiles, path: &FilePath, entry: Result<Entry, PluginError>) -> Rc<Open> {
    match entry {
        Ok(entry) => Open::new(files, path, &entry),
        Err(problem) => {
            let state = FileState {
                problem: Some(problem),
                ..FileState::default()
            };
            Open::known(files, path, path.name(), state)
        }
    }
}

fn step_to(shared: &SharedCell, viewed: &ViewedCell, step: u64, shown: Rc<Open>) -> Rc<Open> {
    let before = {
        let mut viewed = viewed.borrow_mut();
        viewed.step = None;
        viewed.last_step = step;
        std::mem::replace(&mut viewed.shown, Rc::clone(&shown))
    };
    overtake(shared, &before);
    let mut shared = shared.borrow_mut();
    if let Err(error) = shared.saved.begin_anew() {
        shared.host.log(
            LogLevel::Error,
            &format!("The state did not begin anew: {error}"),
        );
    }
    shared.has_stepped = true;
    shared.leave_texts();
    let path = object(vec![("path", shown.path.to_core())]);
    tell(&mut shared, "showing", path);
    shown
}
