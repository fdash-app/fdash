//! What a handler answers: nothing, or work that goes on while the user does.
use std::any::Any;
use std::marker::PhantomData;
use std::pin::Pin;
use std::rc::Rc;

use super::context::Cx;
use super::erased::{AnyCx, Of};
use super::error::{Error, Result};

pub(crate) type LocalFuture<T> = Pin<Box<dyn Future<Output = T>>>;

/// Work that a handler answers, made by [`Screen::work`](super::Screen::work) and what stands beside it. Its button is busy until it
/// ends, and when it fails the reason stands at the element.
#[must_use = "work begins only when the handler answers it"]
pub struct Work<S>(pub(crate) AnyWork, Of<S>);

/// Work of a screen, whatever its type.
#[must_use]
pub(crate) enum AnyWork {
    Nothing,
    Failed(Error),
    Future(Start),
    Paste(Paste),
}

pub(crate) type Start = Box<dyn FnOnce(AnyCx) -> LocalFuture<Result>>;

/// A handler that runs once.
pub(crate) type Once = Box<dyn FnOnce(&mut dyn Any) -> AnyWork>;

/// A handler that hears one thing, kept for as long as it may happen again.
pub(crate) type Hears<T> = Rc<dyn Fn(&mut dyn Any, T) -> AnyWork>;

/// Many cells at once: what fails stands at its cell.
pub(crate) struct Paste {
    pub table: String,
    pub cells: Vec<CellWork>,
    /// Hears at the end of the rows with a cell that did not fail.
    pub done: Option<Hears<Vec<String>>>,
}

pub(crate) struct CellWork {
    pub row: String,
    pub column: String,
    pub work: AnyWork,
}

impl<S: 'static> Work<S> {
    pub(crate) const NOTHING: Self = Self(AnyWork::Nothing, PhantomData);

    pub(crate) fn of(work: AnyWork) -> Self {
        Self(work, PhantomData)
    }

    pub(crate) fn failed(error: Error) -> Self {
        Self(AnyWork::Failed(error), PhantomData)
    }

    pub(crate) fn new<F>(run: impl FnOnce(Cx<S>) -> F + 'static) -> Self
    where
        F: Future<Output = Result> + 'static,
    {
        Self(AnyWork::new(|cx| run(Cx::of(cx))), PhantomData)
    }
}

impl AnyWork {
    pub fn new<F>(run: impl FnOnce(AnyCx) -> F + 'static) -> Self
    where
        F: Future<Output = Result> + 'static,
    {
        Self::Future(Box::new(|cx| Box::pin(run(cx))))
    }

    /// Whether there is no work and nothing failed.
    pub fn is_nothing(&self) -> bool {
        matches!(self, Self::Nothing)
    }

    /// Runs `next` once this one has ended well; at once when there is nothing to wait for.
    pub fn then(self, state: &mut dyn Any, next: Once) -> Self {
        match self {
            Self::Nothing => next(state),
            Self::Future(start) => Self::new(async move |cx: AnyCx| {
                start(cx.clone()).await?;
                let (mut next, mut work) = (Some(next), Self::Nothing);
                cx.update(&mut |state| {
                    if let Some(next) = next.take() {
                        work = next(state);
                    }
                });
                work.run(cx).await
            }),
            other => other,
        }
    }

    /// Both, one after the other.
    pub fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::Nothing, other) => other,
            (one, Self::Nothing) => one,
            (one, other) => Self::new(async move |cx: AnyCx| {
                one.run(cx.clone()).await?;
                other.run(cx).await
            }),
        }
    }

    async fn run(self, cx: AnyCx) -> Result {
        match self {
            // Only a table answers what was pasted, and the session takes that apart.
            Self::Nothing | Self::Paste(_) => Ok(()),
            Self::Failed(error) => Err(error),
            Self::Future(start) => start(cx).await,
        }
    }
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for () {}
    impl<S> Sealed for super::Work<S> {}
    impl Sealed for crate::screen::KeyAct {}
    impl Sealed for crate::screen::TextAct {}
    impl Sealed for crate::screen::LineAct {}
    impl Sealed for crate::screen::TextSet {}
}

/// What a handler may answer.
#[diagnostic::on_unimplemented(
    message = "a handler answers nothing, work or an act of a view, not `{Self}`",
    label = "answers `{Self}`",
    note = "end it with `;` when there is nothing to wait for",
    note = "answer `Self::work(async move |cx| ...)` for what takes time, and `Self::refuse(\"why\")` for what does not count"
)]
pub trait Handled<S>: sealed::Sealed {
    #[doc(hidden)]
    fn into_work(self) -> Work<S>;
}

impl<S: 'static> Handled<S> for () {
    fn into_work(self) -> Work<S> {
        Work::NOTHING
    }
}

impl<S> Handled<S> for Work<S> {
    fn into_work(self) -> Self {
        self
    }
}
