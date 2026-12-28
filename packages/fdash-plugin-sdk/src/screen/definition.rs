//! What an author writes: a type with the state of a screen, and what it shows.
use std::any::Any;
use std::marker::PhantomData;
use std::rc::Rc;

use serde::Serialize;

use super::context::Cx;
use super::erased::{Of, typed};
use super::error::{Error, Result};
use super::ui::{Area, Menu, MenuItems};
use super::work::{AnyWork, Handled, Work};

/// A screen that fdash draws. Its fields are the state. The README has an example.
#[expect(
    async_fn_in_trait,
    reason = "a component has one thread, so nobody needs the futures to be Send"
)]
pub trait Screen: Sized + 'static {
    /// Once for each opened screen; until it has ended fdash says that the screen loads.
    async fn open(cx: Cx<Self>) -> Result<Self>;

    /// What the screen shows now, from above. It only reads, and runs again after everything that happened.
    fn view(&self, ui: &mut Area<Self>);

    /// Shortcuts that belong to no element.
    fn shortcuts(&self, _keys: &mut Shortcuts<Self>) {}

    /// What `cx.saved_state()` answers when this tab is opened again, after a restart of the plugin or of fdash. JSON of at most 16 KiB.
    fn saved_state(&self) -> impl Serialize {}

    /// What `cx.remembered()` answers whenever the user opens this screen: how they like it, in an object of
    /// [`State`](super::State)s, `&self.look`. fdash stores each field under its name when it changes: for the user, on the server, for
    /// computers and phones apart. At most 16 KiB.
    fn remember(&self) -> impl Serialize {}

    /// Work that a handler answers: `Self::work(async move |cx| ...)`.
    fn work<F>(run: impl FnOnce(Cx<Self>) -> F + 'static) -> Work<Self>
    where
        F: Future<Output = Result> + 'static,
    {
        Work::new(run)
    }

    /// Actions in one line, which is put into a bar or into the header: `Self::menu(|menu| ...)`, see [`Menu`].
    #[track_caller]
    fn menu<'a>(items: impl FnOnce(&mut MenuItems<Self>) + 'a) -> Menu<'a, Self> {
        Menu::new(items)
    }

    /// What the user did does not count, and `reason` stands where they did it.
    fn refuse(reason: impl Into<String>) -> Work<Self> {
        Work::failed(Error::new(reason))
    }

    /// For the branch of a handler that has no work, where another one has.
    fn nothing() -> Work<Self> {
        Work::NOTHING
    }

    /// Puts the focus into the field with this key, which may appear with the same change, and selects what is in it.
    fn focus(key: impl Into<String>) -> Work<Self> {
        let key = key.into();
        Self::work(async move |cx| cx.focus(&key).await)
    }
}

pub(crate) type Run = Rc<dyn Fn(&mut dyn Any) -> AnyWork>;

/// What the keys of a shortcut do.
pub(crate) struct Keys {
    pub name: String,
    pub run: Run,
    pub repeats: bool,
}

/// What keys do that belong to no element.
pub struct Shortcuts<S> {
    pub(crate) all: Vec<Keys>,
    of: Of<S>,
}

impl<S: 'static> Shortcuts<S> {
    pub(crate) fn new() -> Self {
        Self {
            all: vec![],
            of: PhantomData,
        }
    }

    /// `name` is that of the shortcut in the manifest. An element with the same one goes before it, and while a dialog is open only its
    /// elements have keys.
    pub fn on<R: Handled<S>>(
        &mut self,
        name: &str,
        handler: impl Fn(&mut S) -> R + 'static,
    ) -> Shortcut<'_> {
        let run = move |state: &mut dyn Any| typed(state, |state| handler(state).into_work().0);
        let keys = Keys {
            name: name.to_owned(),
            run: Rc::new(run),
            repeats: false,
        };
        Shortcut(self.all.push_mut(keys))
    }
}

/// A shortcut that belongs to no element.
pub struct Shortcut<'a>(&'a mut Keys);

impl Shortcut<'_> {
    /// While the key is held it does this again and again, each time once the time before is done.
    pub fn repeats(self) {
        self.0.repeats = true;
    }
}
