//! What an area and a bar both hold, for a method that writes into either.
use super::button::NewButton;
use super::choice::Choice;
use super::content::{Image, ShownText};
use super::field::{Chosen, NewField};
use super::kinds::{Check, Digits, Pick, Sift, Text};
use super::numbers::Number;
use super::words::Picture;
use super::{Area, Bar, Link, Menu};
use crate::screen::session::Task;
use crate::screen::text_edit::AnyTextView;

mod sealed {
    pub trait Sealed {}
    impl<S> Sealed for super::Area<S> {}
    impl<S> Sealed for super::Bar<S> {}
}

/// An [`Area`] or a [`Bar`], for a method that is called with both: `fn search(&self, ui: &mut impl Controls<Self>)`. Its methods are those
/// of the two.
pub trait Controls<S: 'static>: sealed::Sealed {
    #[must_use = "a key belongs to the part that is written with it"]
    fn key(&mut self, key: impl ToString) -> &mut Self;
    #[track_caller]
    fn text(&mut self, text: impl Into<String>) -> ShownText<S>;
    #[track_caller]
    fn text_place(&mut self, view: &impl AnyTextView);
    #[track_caller]
    fn button(&mut self, label: impl Into<String>) -> NewButton<S>;
    fn menu(&mut self, menu: Menu<'_, S>);
    #[track_caller]
    fn link(&mut self, label: impl Into<String>, url: impl Into<String>) -> Link<S>;
    #[track_caller]
    fn spacer(&mut self);
    #[track_caller]
    fn progress(&mut self, task: &Task);
    #[track_caller]
    fn image(&mut self, picture: Picture, alt: impl Into<String>) -> Image<S>;
    #[track_caller]
    fn text_field(&mut self, label: impl Into<String>) -> NewField<S, Text>;
    #[track_caller]
    fn number_field<N: Number>(&mut self, label: impl Into<String>) -> NewField<S, Digits<N>>;
    #[track_caller]
    fn checkbox(&mut self, label: impl Into<String>) -> NewField<S, Check>;
    #[track_caller]
    fn select<T: Chosen>(
        &mut self,
        label: impl Into<String>,
        choices: impl IntoIterator<Item = impl Into<Choice<T>>>,
    ) -> NewField<S, Pick<T>>;
    #[track_caller]
    fn filter<T: Chosen>(
        &mut self,
        label: impl Into<String>,
        choices: impl IntoIterator<Item = impl Into<Choice<T>>>,
    ) -> NewField<S, Sift<T>>;
}

/// Each calls the method of the same name, which goes before that of a trait.
macro_rules! controls {
    ($($in:ident)+) => {$(
        impl<S: 'static> Controls<S> for $in<S> {
            fn key(&mut self, key: impl ToString) -> &mut Self {
                self.key(key)
            }

            #[track_caller]
            fn text(&mut self, text: impl Into<String>) -> ShownText<S> {
                self.text(text)
            }

            #[track_caller]
            fn text_place(&mut self, view: &impl AnyTextView) {
                self.text_place(view);
            }

            #[track_caller]
            fn button(&mut self, label: impl Into<String>) -> NewButton<S> {
                self.button(label)
            }

            fn menu(&mut self, menu: Menu<'_, S>) {
                self.menu(menu);
            }

            #[track_caller]
            fn link(&mut self, label: impl Into<String>, url: impl Into<String>) -> Link<S> {
                self.link(label, url)
            }

            #[track_caller]
            fn spacer(&mut self) {
                self.spacer();
            }

            #[track_caller]
            fn progress(&mut self, task: &Task) {
                self.progress(task);
            }

            #[track_caller]
            fn image(&mut self, picture: Picture, alt: impl Into<String>) -> Image<S> {
                self.image(picture, alt)
            }

            #[track_caller]
            fn text_field(&mut self, label: impl Into<String>) -> NewField<S, Text> {
                self.text_field(label)
            }

            #[track_caller]
            fn number_field<N: Number>(&mut self, label: impl Into<String>) -> NewField<S, Digits<N>> {
                self.number_field(label)
            }

            #[track_caller]
            fn checkbox(&mut self, label: impl Into<String>) -> NewField<S, Check> {
                self.checkbox(label)
            }

            #[track_caller]
            fn select<T: Chosen>(
                &mut self,
                label: impl Into<String>,
                choices: impl IntoIterator<Item = impl Into<Choice<T>>>,
            ) -> NewField<S, Pick<T>> {
                self.select(label, choices)
            }

            #[track_caller]
            fn filter<T: Chosen>(
                &mut self,
                label: impl Into<String>,
                choices: impl IntoIterator<Item = impl Into<Choice<T>>>,
            ) -> NewField<S, Sift<T>> {
                self.filter(label, choices)
            }
        }
    )+};
}
controls!(Area Bar);
