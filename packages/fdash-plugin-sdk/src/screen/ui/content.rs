//! What is there to read: texts, banners, facts, images, snippets and cards.
use std::any::Any;
use std::rc::Rc;

use serde_json::{Map, Value};

use super::button::NewButton;
use super::parts::{PartsOf, Spot, SpotOf};
use super::words::{ImageSize, Picture, PictureShape, Tone};
use super::{Buttons, buttons_of};
use crate::screen::drawing::text;
use crate::screen::error::Error;
use crate::screen::session::Task;
use crate::screen::wire::object;
use crate::screen::work::{AnyWork, Handled, Work};

/// A text while its options are given.
pub struct ShownText<S>(pub(crate) SpotOf<S>);

impl<S: 'static> ShownText<S> {
    pub fn tone(self, tone: Tone) -> Self {
        self.0.set("tone", tone);
        self
    }

    /// It counts more than what is around it.
    pub fn strong(self) -> Self {
        self.0.flag("strong", true);
        self
    }

    /// A screen reader says it when it changes.
    pub fn announce(self) -> Self {
        self.0.flag("announce", true);
        self
    }

    #[deprecated(since = "0.7.1", note = "say `.tone(Tone::Quiet)`")]
    pub fn quiet(self) -> Self {
        self.tone(Tone::Quiet)
    }

    #[deprecated(since = "0.7.1", note = "say `.announce()`")]
    pub fn status(self) -> Self {
        self.announce()
    }
}

/// A heading while its options are given.
pub struct ShownTitle<S>(pub(crate) SpotOf<S>);

impl<S: 'static> ShownTitle<S> {
    pub fn tone(self, tone: Tone) -> Self {
        self.0.set("tone", tone);
        self
    }
}

/// Something the user should not miss, while its options are given.
pub struct Banner<S>(pub(crate) SpotOf<S>);

impl<S: 'static> Banner<S> {
    /// `Info` without it.
    pub fn tone(self, tone: Tone) -> Self {
        self.0.set("tone", tone);
        self
    }

    pub fn actions(self, buttons: impl FnOnce(&mut Buttons<S>)) -> Self {
        let ids = buttons_of(&self.0, "", None, buttons);
        self.0.set("children", ids);
        self
    }
}

/// An object made of a few texts, some of which may be missing.
macro_rules! with {
    ($($(#[$doc:meta])* $name:ident),+) => {
        $($(#[$doc])* pub fn $name(self, $name: impl Into<String>) -> Self {
            self.with(stringify!($name), $name.into().into())
        })+

        fn with(mut self, name: &str, value: Value) -> Self {
            self.0.insert(name.to_owned(), value);
            self
        }
    };
}

/// A name with its value.
#[derive(Debug, Clone)]
pub struct Fact(pub(crate) Map<String, Value>);

impl Fact {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self(object(vec![
            ("name", name.into().into()),
            ("value", value.into().into()),
        ]))
    }

    with!(
        /// The value before, where it shows a change.
        was,
        /// A remark on the value, such as where it is from.
        info
    );

    /// Of the value.
    pub fn tone(self, tone: Tone) -> Self {
        self.with("tone", tone.into())
    }
}

/// A text to pick.
#[derive(Debug, Clone)]
pub struct Snippet(pub(crate) Map<String, Value>);

impl Snippet {
    pub fn new(text: impl Into<String>) -> Self {
        Self(object(vec![("text", text.into().into())]))
    }

    with!(
        /// What stands on the button instead of the text.
        label,
        info
    );
}

/// A thing to choose, with more to say than a label.
#[derive(Debug, Clone)]
pub struct Card(pub(crate) Map<String, Value>);

impl Card {
    /// `key` says which one it is, as that of a row does.
    pub fn new(key: impl ToString, title: impl Into<String>) -> Self {
        Self(object(vec![
            ("key", key.to_string().into()),
            ("title", title.into().into()),
        ]))
    }

    with!(
        subtitle,
        text,
        /// A mark: "In the file".
        badge
    );

    /// Of the badge.
    pub fn badge_tone(self, tone: Tone) -> Self {
        self.with("badgeTone", tone.into())
    }

    pub fn picture(self, picture: Picture) -> Self {
        self.with("picture", picture.into())
    }

    pub fn selected(self, is_selected: bool) -> Self {
        match is_selected {
            true => self.with("selected", true.into()),
            false => self,
        }
    }

    /// Short ones, beside each other: "112 min".
    pub fn facts(self, facts: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let facts: Vec<String> = facts.into_iter().map(Into::into).collect();
        self.with("facts", facts.into())
    }
}

/// Cards before it is said what happens when one is chosen.
#[must_use = "cards do nothing without `.on_open(...)`"]
pub struct NewCards<S>(pub(crate) SpotOf<S>, pub(crate) Vec<String>);

/// Cards while their options are given.
pub struct Cards<S>(SpotOf<S>);

impl<S: 'static> NewCards<S> {
    pub(crate) fn new(
        mut spot: SpotOf<S>,
        label: &str,
        cards: impl IntoIterator<Item = Card>,
    ) -> Self {
        let cards: Vec<_> = cards.into_iter().map(|Card(says)| says).collect();
        let keys = cards.iter().map(|card| card.get("key")?.as_str());
        let keys = keys.map(|key| key.unwrap_or_default().to_owned()).collect();
        spot.add(
            "cards",
            vec![("label", label.into()), ("items", cards.into())],
        );
        Self(spot, keys)
    }

    /// The handler gets the key of the card.
    pub fn on_open<R: Handled<S>>(
        self,
        handler: impl Fn(&mut S, String) -> R + 'static,
    ) -> Cards<S> {
        let Self(spot, keys) = self;
        spot.listen("open", move |state, message| {
            let key = text(message, "row").to_owned();
            match keys.contains(&key) {
                true => handler(state, key).into_work(),
                false => Work::failed(Error::screen_changed("")),
            }
        });
        Cards(spot)
    }
}

impl<S: 'static> Cards<S> {
    pub fn disabled(self, is_disabled: bool) -> Self {
        self.0.flag("disabled", is_disabled);
        self
    }

    /// The room for their pictures.
    pub fn pictures(self, shape: PictureShape) -> Self {
        self.0.set("pictures", shape);
        self
    }
}

/// An image while its options are given.
pub struct Image<S>(pub(crate) SpotOf<S>);

impl<S: 'static> Image<S> {
    pub fn size(self, size: ImageSize) -> Self {
        self.0.set("size", size);
        self
    }

    pub fn shape(self, shape: PictureShape) -> Self {
        self.0.set("shape", shape);
        self
    }
}

/// Texts to pick, while their options are given.
pub struct Snippets<S>(pub(crate) SpotOf<S>);

impl<S: 'static> Snippets<S> {
    pub fn disabled(self, is_disabled: bool) -> Self {
        self.0.flag("disabled", is_disabled);
        self
    }
}

/// How far a task is, with Cancel; nothing once it ended well, and the reason when it failed.
pub(crate) fn progress(mut spot: Spot, task: &Task) {
    let title = task.title();
    if task.is_running() {
        let progress = task.progress();
        let says = vec![
            ("label", title.into()),
            ("done", progress.items_done.into()),
            ("total", progress.items_total.into()),
            ("cancellable", true.into()),
        ];
        spot.add("progress", says);
        let task = task.clone();
        let cancel = move |_: &mut dyn Any, _: &Value| {
            let task = task.clone();
            AnyWork::new(async move |_| task.cancel().await)
        };
        spot.listen_any("press", Rc::new(cancel));
        return;
    }
    match task.error() {
        None => spot.add("text", vec![("text", "".into())]),
        Some(error) => {
            let text = format!("{title}: {error}");
            let tone = task.status().tone();
            spot.add("banner", vec![("tone", tone.into()), ("text", text.into())]);
        }
    }
}

impl<S: 'static> Buttons<S> {
    pub(crate) fn new(parts: PartsOf<S>) -> Self {
        Self(parts)
    }

    /// Names the next button, for one whose label changes.
    #[must_use = "a key belongs to the part that is written with it"]
    pub fn key(&mut self, key: impl ToString) -> &mut Self {
        self.0.name_next(key.to_string());
        self
    }

    #[track_caller]
    pub fn button(&mut self, label: impl Into<String>) -> NewButton<S> {
        let spot = self.0.spot(std::panic::Location::caller());
        NewButton::new(spot, &label.into())
    }
}
