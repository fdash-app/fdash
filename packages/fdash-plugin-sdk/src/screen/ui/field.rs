//! Fields: a value that the user changes, bound to a state or decided about by a handler.
use std::marker::PhantomData;

use serde::Serialize;
use serde_json::{Map, Value};

use super::kinds::{Check, Digits, Kind, Pick, Sift, Text, refusal};
use super::numbers::{Number, Range};
use super::parts::{Spot, SpotOf};
use super::words::{FieldKind, Icon, Show, number};
use crate::screen::state::State;
use crate::screen::text_view::KeyAct;
use crate::screen::wire::object;
use crate::screen::work::{Handled, Work};

/// The user changes a [`State`] with it.
pub struct Bound;
/// A handler decides what becomes of what the user does.
pub struct Decided;

/// It has a handler for Enter, beside what `How` says.
pub struct Submitted<How>(PhantomData<How>);

mod sealed {
    pub trait Sealed {}
    impl Sealed for super::Bound {}
    impl<How: Sealed> Sealed for super::Submitted<How> {}
}

/// The state has the new value before a handler hears of it. Only this crate says so of a type.
pub trait IsBound: sealed::Sealed {}
impl IsBound for Bound {}
impl<How: IsBound> IsBound for Submitted<How> {}

/// A field before it is said which value it shows.
#[must_use = "a field shows only with `.bind(&state)`, or with `.value(...)` and `.on_change(...)`"]
pub struct NewField<S, K> {
    pub(crate) spot: SpotOf<S>,
    kind: K,
    pub(crate) label: String,
    /// The type of the element.
    element: &'static str,
    /// What it says beside the value.
    says: Map<String, Value>,
}

/// Writes a field with its value.
fn show(spot: &mut Spot, element: &str, label: String, mut says: Map<String, Value>, value: Value) {
    let refused = match element {
        "filter" | "splitter" => None,
        _ => refusal(spot, &label, &value),
    };
    // A border needs no label.
    if !(element == "splitter" && label.is_empty()) {
        says.insert("label".to_owned(), label.into());
    }
    // Without a choice there is nothing to show; what is written of it later finds no element.
    let has_none = says
        .get("options")
        .and_then(Value::as_array)
        .is_some_and(Vec::is_empty);
    if element == "filter" && has_none {
        return;
    }
    says.insert("value".to_owned(), value);
    if let Some(refused) = refused {
        says.insert("error".to_owned(), refused.into());
        says.insert("refused".to_owned(), true.into());
    }
    spot.add_object(element, says);
}

/// A field that shows a value which its handler decides about.
#[must_use = "what the user does here goes nowhere without `.on_change(...)`; take `.bind(&state)` where nothing is decided"]
pub struct NewValue<S, K> {
    spot: SpotOf<S>,
    kind: K,
}

/// A field that has all it needs; the rest are options.
pub struct Field<S, K, How> {
    spot: SpotOf<S>,
    kind: K,
    how: PhantomData<How>,
}

/// No field without a value has it, so the compiler says what is missing.
#[diagnostic::on_unimplemented(
    message = "the field does not say what it shows",
    label = "write `.value(...)` before it",
    note = "or `.bind(&self.state)`, and no handler, where nothing is decided"
)]
pub trait HasValue {}

impl<S: 'static, K: Kind + Clone> NewField<S, K> {
    #[doc(hidden)]
    pub fn on_change<R: Handled<S>>(self, _: impl Fn(&mut S, K::Value) -> R + 'static)
    where
        Self: HasValue,
    {
    }

    pub(crate) fn new(spot: SpotOf<S>, kind: K, label: &str, element: &'static str) -> Self {
        Self {
            spot,
            kind,
            label: label.to_owned(),
            element,
            says: Map::new(),
        }
    }

    pub(crate) fn saying(mut self, says: Map<String, Value>) -> Self {
        self.says = says;
        self
    }

    pub(crate) fn show(mut self, value: &K::Value) -> NewValue<S, K> {
        let value = self.kind.tell(value);
        show(&mut self.spot, self.element, self.label, self.says, value);
        NewValue {
            spot: self.spot,
            kind: self.kind,
        }
    }

    /// A kept value that the element cannot show must not keep the screen from being drawn.
    pub(crate) fn put_right(&self, state: &State<K::Value>) {
        if state.put_right(|value| self.kind.can_show(value)) {
            let to = self.spot.to.borrow();
            to.known.borrow_mut().has_moved = true;
        }
    }

    /// The user changes this state, and nobody has to write a handler.
    pub fn bind(self, state: &State<K::Value>) -> Field<S, K, Bound> {
        self.put_right(state);
        let NewValue { spot, kind } = self.show(&state.borrow());
        spot.to.borrow_mut().bind(&spot.id, state.any());
        let (own, state) = (kind.clone(), state.shared());
        spot.listen("change", move |_, message| match own.read(message) {
            Ok(Some(value)) => {
                state.set(value);
                Work::NOTHING
            }
            Ok(None) => Work::NOTHING,
            Err(error) => Work::failed(error),
        });
        Field {
            spot,
            kind,
            how: PhantomData,
        }
    }
}

impl<S: 'static> NewField<S, Text> {
    pub fn value(self, value: impl Into<String>) -> NewValue<S, Text> {
        self.show(&value.into())
    }
}

macro_rules! shows_its_value {
    ($(<$($type:ident: $bound:path)?> $kind:ty),+) => {$(
        impl<S: 'static, $($type: $bound)?> NewField<S, $kind> {
            /// What stands there now. The handler of `on_change` decides what comes next.
            pub fn value(self, value: <$kind as Kind>::Value) -> NewValue<S, $kind> {
                self.show(&value)
            }
        }
    )+};
}
shows_its_value!(<> Check, <N: Number> Digits<N>, <T: Chosen> Pick<T>, <T: Chosen> Sift<T>);

/// What can be chosen from.
pub trait Chosen: Clone + Serialize + 'static {}
impl<T: Clone + Serialize + 'static> Chosen for T {}

impl<S: 'static, K: Kind + Clone> NewValue<S, K> {
    pub fn on_change<R: Handled<S>>(
        self,
        handler: impl Fn(&mut S, K::Value) -> R + 'static,
    ) -> Field<S, K, Decided> {
        let Self { spot, kind } = self;
        let own = kind.clone();
        spot.listen("change", move |state, message| match own.read(message) {
            Ok(Some(value)) => handler(state, value).into_work(),
            Ok(None) => Work::NOTHING,
            Err(error) => Work::failed(error),
        });
        Field {
            spot,
            kind,
            how: PhantomData,
        }
    }
}

impl<S: 'static, K: Kind + Clone, How: IsBound> Field<S, K, How> {
    /// What else happens: it gets the new value, which the state has already.
    pub fn on_change<R: Handled<S>>(
        self,
        handler: impl Fn(&mut S, K::Value) -> R + 'static,
    ) -> Self {
        let own = self.kind.clone();
        let write = self.spot.to.borrow().listener(&self.spot.id, "change");
        self.spot.listen("change", move |state, message| {
            let written = write.as_ref().map(|write| Work::of(write(state, message)));
            match (written, own.read(message)) {
                (Some(failed), _) if !failed.0.is_nothing() => failed,
                (_, Ok(Some(value))) => handler(state, value).into_work(),
                (_, Ok(None)) => Work::NOTHING,
                (_, Err(error)) => Work::failed(error),
            }
        });
        self
    }
}

macro_rules! disabled {
    ($(<$($type:ident)?> $kind:ty),+) => {$(
        impl<S: 'static, How, $($type: 'static)?> Field<S, $kind, How> {
            pub fn disabled(self, is_disabled: bool) -> Self {
                self.spot.flag("disabled", is_disabled);
                self
            }
        }
    )+};
}
disabled!(<> Text, <> Check, <N> Digits<N>, <T> Pick<T>, <T> Sift<T>);

macro_rules! lines_below {
    ($(<$($type:ident)?> $kind:ty),+) => {$(
        impl<S: 'static, How, $($type: 'static)?> Field<S, $kind, How> {
            /// A line below the field.
            pub fn info(self, info: impl Into<String>) -> Self {
                self.spot.set("info", info.into());
                self
            }

            /// What is wrong with the value, if anything; it takes the place of `info`.
            pub fn error(self, error: Option<impl Into<String>>) -> Self {
                if let Some(error) = error {
                    self.spot.set("error", error.into());
                }
                self
            }
        }
    )+};
}
lines_below!(<> Text, <> Check, <N> Digits<N>, <T> Pick<T>);

macro_rules! stands_in_menu {
    ($(<$($type:ident)?> $kind:ty),+) => {$(
        impl<S: 'static, How, $($type: 'static)?> Field<S, $kind, How> {
            /// Whether it is seen in a [`Menu`](super::Menu).
            pub fn show(self, show: Show) -> Self {
                self.spot.set("show", show);
                self
            }
        }
    )+};
}
stands_in_menu!(<> Check, <T> Pick<T>, <T> Sift<T>);

impl<S: 'static, How> Field<S, Check, How> {
    /// As [`Button::icon`](super::Button::icon).
    pub fn icon(self, icon: Icon) -> Self {
        self.spot.set("icon", icon);
        self
    }

    /// The name of a shortcut, as at a [`Button`](super::Button).
    pub fn shortcut(self, name: &str) -> Self {
        self.spot.set("shortcut", name);
        self
    }
}

macro_rules! goes_to_field {
    ($(<$($type:ident)?> $kind:ty),+) => {$(
        impl<S: 'static, How, $($type: 'static)?> Field<S, $kind, How> {
            /// The name of a shortcut, as at a [`Button`](super::Button): its keys put the focus into the field and select its text, at once
            /// and also while the plugin is busy or away, and a folded section around it opens.
            pub fn shortcut(self, name: &str) -> Self {
                self.spot.set("shortcut", name);
                self
            }
        }
    )+};
}
goes_to_field!(<> Text, <N> Digits<N>, <T> Pick<T>, <T> Sift<T>);

impl<S: 'static, How> Field<S, Text, How> {
    pub fn kind(self, kind: FieldKind) -> Self {
        self.spot.set("kind", kind);
        self
    }

    pub fn placeholder(self, text: impl Into<String>) -> Self {
        self.spot.set("placeholder", text.into());
        self
    }

    /// It stands for several things with different values. Give it an empty value; it is written only when something was typed.
    pub fn mixed(self, is_mixed: bool) -> Self {
        self.spot.flag("mixed", is_mixed);
        self
    }

    /// Values the user may take, such as those that are there already; any other one counts too.
    pub fn suggestions(self, all: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let all: Vec<String> = all.into_iter().map(Into::into).collect();
        self.spot.set("suggestions", all);
        self
    }

    /// It takes several lines and grows with them.
    pub fn multiline(self) -> Self {
        self.spot.flag("multiline", true);
        self
    }

    pub fn max_length(self, characters: usize) -> Self {
        self.spot.set("maxLength", characters);
        self
    }

    /// `snippets` write into it, between these two texts.
    pub fn snippets(self, before: &str, after: &str) -> Self {
        let around = object(vec![("before", before.into()), ("after", after.into())]);
        self.spot.set("snippets", around);
        self
    }

    /// Enter, with Ctrl where the text has several lines. Without it Enter presses the primary button of the same part. An Enter with a
    /// modifier that a shortcut of the screen has, such as Shift+Enter, is the shortcut's.
    pub fn on_submit<R: Handled<S>>(
        self,
        handler: impl Fn(&mut S) -> R + 'static,
    ) -> Field<S, Text, Submitted<How>> {
        self.spot.flag("submits", true);
        self.spot.hear("submit", handler);
        self.submitted()
    }

    /// Enter, in place of `on_submit`: fdash does it itself, once the plugin has the text that was typed.
    pub fn does(self, act: KeyAct) -> Field<S, Text, Submitted<How>> {
        self.spot.act(&act);
        self.submitted()
    }

    fn submitted(self) -> Field<S, Text, Submitted<How>> {
        Field {
            spot: self.spot,
            kind: self.kind,
            how: PhantomData,
        }
    }
}

impl<S: 'static, How> Field<S, Text, Submitted<How>> {
    /// While Enter is held the handler of `on_submit` runs, or fdash does it, again and again, each time once the time before is done.
    pub fn repeats(self) -> Self {
        self.spot.flag("repeats", true);
        self
    }
}

impl<S: 'static, N: Number, How> Field<S, Digits<N>, How> {
    fn limit(self, name: &str, end: N, change: impl Fn(&mut Range, f64)) -> Self {
        if let Some(end) = end.told() {
            let mut range = self.kind.range.get();
            change(&mut range, end);
            self.kind.range.set(range);
            self.spot.set(name, number(end));
        }
        self
    }

    /// The least that counts; 0 without it where the type has no sign.
    pub fn min(self, least: N) -> Self {
        self.limit("min", least, |range, least| range.min = Some(least))
    }

    pub fn max(self, most: N) -> Self {
        self.limit("max", most, |range, most| range.max = Some(most))
    }

    /// It stands for several things with different values.
    pub fn mixed(self, is_mixed: bool) -> Self {
        self.spot.flag("mixed", is_mixed);
        self
    }
}
