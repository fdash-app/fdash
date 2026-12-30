//! Which parts may stand in which container.
use std::panic::Location;

use super::arrange::{Closable, NewDetails, Placed, Section};
use super::button::NewButton;
use super::choice::Choice;
use super::content::{Card, Fact, Image, NewCards, ShownText, ShownTitle};
use super::ended::Ended;
use super::field::{Chosen, NewField};
use super::kinds::{Check, Digits, Pick, Sift, Text};
use super::menu::{Link, Menu, MenuItems};
use super::new_fields::Splitter;
use super::numbers::Number;
use super::text_edit::ShownEdit;
use super::text_view::{ShownView, text_place};
use super::words::Picture;
use super::{Area, Bar, Line, Row, content, inside_of, new_fields, record_of};
use crate::screen::session::{About, Task};
use crate::screen::table::{Rows, Table, ToEdit, ToRead, rows_of};
use crate::screen::text_edit::{AnyTextView, TextEdit};
use crate::screen::text_view::TextView;

/// Gives a container the parts that may stand in it. Each is known by the line that calls its method, so all are `track_caller`.
macro_rules! holds {
    ($in:ident: $($part:ident)+) => {
        impl<S: 'static> $in<S> {
            /// Names the next part, so that it stays itself: in a list that changes, and when its label changes ("Move 267 films"). Without it an
            /// element is known by its label and the line of code that writes it.
            #[must_use = "a key belongs to the part that is written with it"]
            pub fn key(&mut self, key: impl ToString) -> &mut Self {
                self.0.name_next(key.to_string());
                self
            }

            /// Two arrangements of one place: `narrow` where that place has little room (under 24 units: about 530 px with a mouse, 720 with
            /// a finger), else `wide`. fdash picks one by the room there is, not by the device, and the plugin does not hear which. A part
            /// with the same key in both is the same one, and so is one that the same line writes in both: call one method from both.
            #[track_caller]
            pub fn by_room<W: Ended, N: Ended>(
                &mut self,
                wide: impl FnOnce(&mut Self) -> W,
                narrow: impl FnOnce(&mut Self) -> N,
            ) {
                let spot = self.0.spot(Location::caller());
                spot.arrange(Self, |inside| inside.0, wide, narrow);
            }

            $(holds!(@$part);)+
        }
    };
    (@text) => {
        #[track_caller]
        pub fn text(&mut self, text: impl Into<String>) -> ShownText<S> {
            let mut spot = self.0.spot(Location::caller());
            spot.add("text", vec![("text", text.into().into())]);
            ShownText(spot)
        }
    };
    (@text_place) => {
        /// Where the user is in the text of a view: how far, or the line at the top, and in one to edit the line and column of the cursor. fdash
        /// says it by itself, without the plugin.
        #[track_caller]
        pub fn text_place(&mut self, view: &impl AnyTextView) {
            text_place(self.0.spot(Location::caller()), view.view());
        }
    };
    (@button) => {
        #[track_caller]
        pub fn button(&mut self, label: impl Into<String>) -> NewButton<S> {
            NewButton::new(self.0.spot(Location::caller()), &label.into())
        }
    };
    (@title) => {
        /// A text that is the heading of what follows, such as the name in the header. Where there is no room it is cut, and whole as a tooltip.
        #[track_caller]
        pub fn title(&mut self, text: impl Into<String>) -> ShownTitle<S> {
            let mut spot = self.0.spot(Location::caller());
            spot.add("text", vec![("text", text.into().into()), ("style", "title".into())]);
            ShownTitle(spot)
        }
    };
    (@menu) => {
        /// Puts a [`Menu`] here.
        pub fn menu(&mut self, menu: Menu<'_, S>) {
            menu.put_into(&mut self.0);
        }
    };
    (@link) => {
        /// A page of the web (`https:`), opened outside of fdash.
        #[track_caller]
        pub fn link(&mut self, label: impl Into<String>, url: impl Into<String>) -> Link<S> {
            let mut spot = self.0.spot(Location::caller());
            spot.add("link", vec![("label", label.into().into()), ("url", url.into().into())]);
            Link(spot)
        }
    };
    (@spacer) => {
        /// Takes the room that is left, so that what follows it goes to the other end.
        #[track_caller]
        pub fn spacer(&mut self) {
            self.0.spot(Location::caller()).add("spacer", vec![]);
        }
    };
    (@progress) => {
        /// How far a task is, with Cancel. It shows nothing once the task ended well, and the reason when it failed.
        #[track_caller]
        pub fn progress(&mut self, task: &Task) {
            content::progress(self.0.spot(Location::caller()).into_any(), task);
        }
    };
    (@image) => {
        /// `alt` says what it shows to who does not see it; empty when a text beside it says so. In a line or a bar it is as high as a line of
        /// text.
        #[track_caller]
        pub fn image(&mut self, picture: Picture, alt: impl Into<String>) -> Image<S> {
            let mut spot = self.0.spot(Location::caller());
            spot.add("image", vec![("picture", picture.into()), ("alt", alt.into().into())]);
            Image(spot)
        }
    };
    (@fields) => {
        #[track_caller]
        pub fn text_field(&mut self, label: impl Into<String>) -> NewField<S, Text> {
            let spot = self.0.spot(Location::caller());
            NewField::new(spot, Text(()), &label.into(), "textField")
        }

        /// The type of its value says which numbers count: `State<u32>` or `State<Option<f64>>`, which may be empty. What does not count is
        /// refused at the field.
        #[track_caller]
        pub fn number_field<N: Number>(&mut self, label: impl Into<String>) -> NewField<S, Digits<N>> {
            new_fields::number_field(self.0.spot(Location::caller()), &label.into())
        }
    };
    (@choices) => {
        #[track_caller]
        pub fn checkbox(&mut self, label: impl Into<String>) -> NewField<S, Check> {
            let spot = self.0.spot(Location::caller());
            NewField::new(spot, Check(()), &label.into(), "checkbox")
        }

        /// One of `choices`, each with its label: `[(Order::Name, "By name"), (Order::Size, "By size")]`. A value that is none of them
        /// shows nothing chosen.
        #[track_caller]
        pub fn select<T: Chosen>(
            &mut self,
            label: impl Into<String>,
            choices: impl IntoIterator<Item = impl Into<Choice<T>>>,
        ) -> NewField<S, Pick<T>> {
            new_fields::select(self.0.spot(Location::caller()), &label.into(), choices)
        }

        /// A few choices that all show, with how much there is of each ([`Choice::count`]). With more than seven `select` is easier to read.
        /// Without any it is left out.
        #[track_caller]
        pub fn filter<T: Chosen>(
            &mut self,
            label: impl Into<String>,
            choices: impl IntoIterator<Item = impl Into<Choice<T>>>,
        ) -> NewField<S, Sift<T>> {
            new_fields::filter(self.0.spot(Location::caller()), &label.into(), choices)
        }
    };
    (@areas) => {
        /// Parts beside each other. Where they lack room fdash puts them below each other, leaves out those with `hides`, and lays details
        /// over.
        #[track_caller]
        pub fn row<E: Ended>(&mut self, parts: impl FnOnce(&mut Row<S>) -> E) -> Placed<S> {
            let spot = self.0.spot(Location::caller());
            let mut inside = Row(spot.parts(""));
            parts(&mut inside);
            Placed(spot.holding("row", inside.0))
        }

        /// Parts below each other.
        #[track_caller]
        pub fn column<E: Ended>(&mut self, parts: impl FnOnce(&mut Area<S>) -> E) -> Placed<S> {
            let spot = self.0.spot(Location::caller());
            let mut inside = Area(spot.parts(""));
            parts(&mut inside);
            Placed(spot.holding("column", inside.0))
        }

        /// Lets the user move the border between the part before it and the part after it; other borders are fixed. The sizes of the two are
        /// where it begins, and `at_least` is how small they get.
        #[track_caller]
        pub fn splitter(&mut self) -> Splitter<S> {
            Splitter::new(self.0.spot(Location::caller()))
        }

        /// Parts that belong together, below a title.
        #[track_caller]
        pub fn section<E: Ended>(
            &mut self,
            title: impl Into<String>,
            parts: impl FnOnce(&mut Area<S>) -> E,
        ) -> Section<S> {
            let mut spot = self.0.spot(Location::caller());
            let mut inside = Area(spot.parts(""));
            parts(&mut inside);
            let children = spot.ids_of(inside.0);
            spot.add("section", vec![("title", title.into().into()), ("children", children.into())]);
            Section(spot)
        }

        /// Things to choose one of.
        #[track_caller]
        pub fn cards(&mut self, label: impl Into<String>, cards: impl IntoIterator<Item = Card>) -> NewCards<S> {
            NewCards::new(self.0.spot(Location::caller()), &label.into(), cards)
        }

        /// The text of a view, of any size, to scroll, select and copy in. A screen reader calls it `label`. See [`text_view`](crate::screen::text_view).
        #[track_caller]
        pub fn text_view(&mut self, label: impl Into<String>, view: &TextView) -> ShownView<S> {
            ShownView::new(self.0.spot(Location::caller()), &label.into(), view)
        }

        /// The text of a file to edit. A screen reader calls it `label`. fdash says above it what the user has to know or decide, such as that the
        /// file changed meanwhile. See [`text_edit`](crate::screen::text_edit).
        #[track_caller]
        pub fn text_edit(&mut self, label: impl Into<String>, edit: &TextEdit) -> ShownEdit<S> {
            ShownEdit::new(self.0.spot(Location::caller()), &label.into(), &edit.0)
        }

        /// Names with their values, to read.
        #[track_caller]
        pub fn facts(&mut self, facts: impl IntoIterator<Item = Fact>) {
            let mut spot = self.0.spot(Location::caller());
            let items: Vec<_> = facts.into_iter().map(|Fact(says)| says).collect();
            spot.add("facts", vec![("items", items.into())]);
        }

        /// Rows of any type. Only those in view are asked for their cells, so there may be many thousands. `key` says which row is which and
        /// never changes for a row: an id, the `key` of a file, not its place.
        #[track_caller]
        pub fn table<'r, Item: 'static, K: ToString + ?Sized + 'static>(
            &mut self,
            label: impl Into<String>,
            rows: impl Into<Rows<'r, Item>>,
            key: fn(&Item) -> &K,
        ) -> Table<'r, S, Item, ToRead> {
            let spot = self.0.spot(Location::caller());
            Table::new(spot.into_any(), label.into(), rows.into(), key, None)
        }

        /// A table whose cells can be edited. `all` answers the rows of the screen: a handler of a column gets the one with the key.
        #[track_caller]
        pub fn editable_table<'r, Item: 'static, K: ToString + ?Sized + 'static>(
            &mut self,
            label: impl Into<String>,
            rows: impl Into<Rows<'r, Item>>,
            key: fn(&Item) -> &K,
            all: fn(&mut S) -> &mut [Item],
        ) -> Table<'r, S, Item, ToEdit> {
            let spot = self.0.spot(Location::caller());
            Table::new(spot.into_any(), label.into(), rows.into(), key, Some(rows_of(all)))
        }
    };
    (@details) => {
        /// What was chosen in the other parts. Without room beside them it covers the screen, with a way back.
        ///
        /// `about` is what the details are about: the key of the row, or [`About::all`] of several. With another one the parts are new ones, so
        /// nothing typed for one record can get into another. Nothing that is edited there belongs into it, such as a name.
        #[track_caller]
        pub fn details<E: Ended>(
            &mut self,
            title: impl Into<String>,
            about: impl Into<About>,
            parts: impl FnOnce(&mut Area<S>) -> E,
        ) -> NewDetails<S> {
            let spot = self.0.spot(Location::caller());
            let record = record_of(&spot, &about.into());
            let children = inside_of(&spot, &record, parts);
            let says = vec![
                ("record", record.as_str().into()),
                ("title", title.into().into()),
                ("children", children.into()),
                ("open", true.into()),
            ];
            NewDetails { closable: Closable::new(spot, "details", says), record }
        }
    };
}

holds!(Area: text title text_place button menu link spacer progress image fields choices areas);
holds!(Row: text title text_place button menu link spacer progress image fields choices areas details);
holds!(Line: text text_place button menu link spacer progress image);
holds!(Bar: text title text_place button menu link spacer progress image fields choices);
holds!(MenuItems: button link choices);
