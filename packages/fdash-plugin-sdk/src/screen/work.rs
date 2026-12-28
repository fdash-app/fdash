//! What a handler answers: nothing, or work that goes on while the user does.
use std::pin::Pin;
use std::rc::Rc;

use super::context::Cx;
use super::error::{Error, Result};

pub(crate) type LocalFuture<T> = Pin<Box<dyn Future<Output = T>>>;

/// Work that a handler answers, made by [`Screen::work`](super::Screen::work) and what stands beside it. Its button is busy until it
/// ends, and when it fails the reason stands at the element.
#[must_use = "work begins only when the handler answers it"]
pub struct Work<S>(pub(crate) Kind<S>);

pub(crate) enum Kind<S> {
    Nothing,
    Failed(Error),
    Future(Start<S>),
    Paste(Paste<S>),
}

pub(crate) type Start<S> = Box<dyn FnOnce(Cx<S>) -> LocalFuture<Result>>;

/// A handler that hears one thing, kept for as long as it may happen again.
pub(crate) type Hears<S, T> = Rc<dyn Fn(&mut S, T) -> Work<S>>;

/// Many cells at once: what fails stands at its cell.
pub(crate) struct Paste<S> {
    pub table: String,
    pub cells: Vec<CellWork<S>>,
    /// Hears at the end of the rows with a cell that did not fail.
    pub done: Option<Hears<S, Vec<String>>>,
}

pub(crate) struct CellWork<S> {
    pub row: String,
    pub column: String,
    pub work: Work<S>,
}

impl<S: 'static> Work<S> {
    pub(crate) const NOTHING: Self = Self(Kind::Nothing);

    /// Whether there is no work and nothing failed.
    pub(crate) fn is_nothing(&self) -> bool {
        matches!(self.0, Kind::Nothing)
    }

    pub(crate) fn failed(error: Error) -> Self {
        Self(Kind::Failed(error))
    }

    pub(crate) fn pasted(paste: Paste<S>) -> Self {
        Self(Kind::Paste(paste))
    }

    pub(crate) fn new<F>(run: impl FnOnce(Cx<S>) -> F + 'static) -> Self
    where
        F: Future<Output = Result> + 'static,
    {
        Self(Kind::Future(Box::new(move |cx| Box::pin(run(cx)))))
    }

    /// Runs `next` once this one has ended well; at once when there is nothing to wait for.
    pub(crate) fn then(self, state: &mut S, next: impl FnOnce(&mut S) -> Self + 'static) -> Self {
        match self.0 {
            Kind::Nothing => next(state),
            Kind::Future(start) => Self::new(async move |cx: Cx<S>| {
                start(cx.clone()).await?;
                let next = cx.update(next);
                next.run(cx).await
            }),
            other => Self(other),
        }
    }

    /// Both, one after the other.
    pub(crate) fn and(self, other: Self) -> Self {
        match (self.0, other.0) {
            (Kind::Nothing, other) => Self(other),
            (one, Kind::Nothing) => Self(one),
            (one, other) => Self::new(async move |cx: Cx<S>| {
                Self(one).run(cx.clone()).await?;
                Self(other).run(cx).await
            }),
        }
    }

    pub(crate) async fn run(self, cx: Cx<S>) -> Result {
        match self.0 {
            // Only a table answers what was pasted, and the session takes that apart.
            Kind::Nothing | Kind::Paste(_) => Ok(()),
            Kind::Failed(error) => Err(error),
            Kind::Future(start) => start(cx).await,
        }
    }
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for () {}
    impl<S> Sealed for super::Work<S> {}
}

/// What a handler may answer.
#[diagnostic::on_unimplemented(
    message = "a handler answers nothing or work, not `{Self}`",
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
