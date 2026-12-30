//! A view of a text: what the user sees of it, and what the plugin does with it.
use std::cell::{Cell, Ref, RefCell};
use std::ops::Range;
use std::rc::Rc;
use std::task::{Poll, Waker};

use serde_json::{Value, json};

use super::drawing::text;
use super::error::{Error, Result};
use super::limits::OWN_TEXT_BYTES;
use super::open_file::OpenScreenFile;
use super::session::{Due, SharedCell};
use super::wire::object;
use super::work::{Handled, LocalFuture, Work};
use crate::text::{OwnText, Text, TextSource, name_of};

/// A text that a view can show: that of an [`OpenScreenFile`], or one of the plugin's own.
#[diagnostic::on_unimplemented(
    message = "a view cannot show this text",
    label = "not the text of a file that the screen opened",
    note = "open the file with `cx.open_file(&path)`, or take a text of your own: `open_text(\"...\")`"
)]
pub trait ShownFile: TextSource + 'static {
    /// `ScreenTextSource` of the contracts, or why it cannot be shown.
    #[doc(hidden)]
    fn source(&self) -> Result<Value, String>;
}

impl ShownFile for OpenScreenFile {
    fn source(&self) -> Result<Value, String> {
        let is_closed = self.open.is_closed.get();
        let says = vec![
            ("from", "file".into()),
            ("path", self.open.path.to_core()),
            ("closed", super::wire::flag(is_closed)),
        ];
        Ok(object(says).into())
    }
}

impl ShownFile for OwnText {
    fn source(&self) -> Result<Value, String> {
        let text = self.get();
        check_own(&text)?;
        Ok(json!({ "from": "own", "text": &*text }))
    }
}

fn check_own(text: &str) -> Result<(), String> {
    match text.len() > OWN_TEXT_BYTES {
        true => Err(format!(
            "A text of the plugin's own has at most {} KiB",
            OWN_TEXT_BYTES / 1024
        )),
        false => Ok(()),
    }
}

impl Text<OwnText> {
    /// Puts another text in its place, at most 256 KiB. A longer one is refused, and the one before stays.
    pub fn set(&self, text: impl Into<Rc<str>>) -> TextSet {
        let text = text.into();
        TextSet(
            check_own(&text)
                .map(|()| self.replace(text))
                .map_err(Error::new),
        )
    }
}

/// Whether an own text was replaced: a handler answers it, so that the reason stands at its element, or work has `.await?` after it.
#[must_use = "a text that is too long was not taken: answer it from the handler, or write `.await?` after it in work"]
pub struct TextSet(Result);

impl IntoFuture for TextSet {
    type Output = Result;
    type IntoFuture = std::future::Ready<Result>;

    fn into_future(self) -> Self::IntoFuture {
        std::future::ready(self.0)
    }
}

impl<S: 'static> Handled<S> for TextSet {
    fn into_work(self) -> Work<S> {
        self.0.map_or_else(Work::failed, |()| Work::NOTHING)
    }
}

/// The text of a view, whatever it is of.
trait AnyText {
    fn source(&self) -> Result<Value, String>;
    fn hear(&self, news: &Value);
}

impl<File: ShownFile> AnyText for Text<File> {
    fn source(&self) -> Result<Value, String> {
        let mut source = self.file().source()?;
        if let (Some(source), Some(name)) =
            (source.as_object_mut(), self.chosen().and_then(name_of))
            && source.get("from") == Some(&"file".into())
        {
            source.insert("encoding".to_owned(), name.into());
        }
        Ok(source)
    }

    fn hear(&self, news: &Value) {
        self.hear(news);
    }
}

thread_local! {
    static IS_DRAWING: Cell<bool> = const { Cell::new(false) };
}

/// Runs the author's view, in which nobody makes a view of a text: it would be another one in every drawing.
pub(crate) fn drawing<T>(view: impl FnOnce() -> T) -> T {
    IS_DRAWING.set(true);
    let drawn = view();
    IS_DRAWING.set(false);
    drawn
}

/// How the search of a view goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextSearch {
    /// It is searched once [`find_next`](TextView::find_next) or another act asks for it.
    Waiting,
    /// How far it is in percent, once that is known.
    Searching {
        percent: Option<u8>,
    },
    /// One was gone to. `count`: how many there are, `number`: which of them it is, both once they are known; until then `percent` of the
    /// counting. `is_uncounted`: the counting was stopped, so there will be no `count`.
    Found {
        number: Option<u64>,
        count: Option<u64>,
        percent: Option<u8>,
        is_uncounted: bool,
    },
    NotFound,
    /// It was stopped before a match was found.
    Stopped,
    Failed {
        reason: String,
    },
}

impl TextSearch {
    pub(super) fn told(search: &Value) -> Option<Self> {
        let number = |name: &str| search.get(name).and_then(Value::as_u64);
        let percent = percent_of(search);
        Some(match text(search, "state") {
            "waiting" => Self::Waiting,
            "searching" => Self::Searching { percent },
            "found" => Self::Found {
                number: number("number"),
                count: number("count"),
                percent,
                is_uncounted: search.get("isUncounted") == Some(&Value::Bool(true)),
            },
            "notFound" => Self::NotFound,
            "stopped" => Self::Stopped,
            "failed" => Self::Failed {
                reason: text(search, "reason").to_owned(),
            },
            _ => return None,
        })
    }
}

/// How far the counting of the lines is on the way to one, in percent, once that is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextCounting {
    pub percent: Option<u8>,
}

/// The line that was gone to. `lines`: how many the text has, once all were counted, which is always so at the last one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextLine {
    pub line: u64,
    pub lines: Option<u64>,
}

fn percent_of(told: &Value) -> Option<u8> {
    told.get("percent")?.as_u64()?.try_into().ok()
}

/// A view of a text, for `ui.text_view(&view)`. fdash scrolls, searches and follows the text by itself; the screen is drawn again when
/// something here changes. A clone is the same view.
///
/// A handler answers what it does with the view (`|this| this.view.find_next()`), and work waits for it (`view.go_to_line(5).await?`).
/// What is done with a view that is not on the screen waits until it is, but for the way to a line in one that left it.
#[derive(Clone)]
pub struct TextView(pub(crate) Rc<Inner>);

pub(crate) struct Inner {
    text: Box<dyn AnyText>,
    /// `ScreenTextNews` of the contracts, as fdash told last.
    news: RefCell<Value>,
    /// `ScreenTextEditNews` of the contracts, for a [`TextEdit`](super::TextEdit).
    edit: RefCell<Value>,
    problem: RefCell<Option<String>>,
    /// What waits to be sent.
    acts: RefCell<Vec<Asked>>,
    /// Of the session that shows it.
    shared: RefCell<Option<SharedCell>>,
    /// It was made in a drawing, which is a mistake.
    is_of_drawing: bool,
}

pub(crate) struct Asked {
    /// `ScreenTextAct` of the contracts.
    pub act: Value,
    pub arrival: Option<Rc<Arrival>>,
}

/// Makes a view of a text. Make it once, in `open`: `let view = text_view(&open_text(&file));`.
pub fn text_view<File: ShownFile>(text: &Text<File>) -> TextView {
    TextView(Rc::new(Inner {
        text: Box::new(text.clone()),
        news: RefCell::default(),
        edit: RefCell::default(),
        problem: RefCell::default(),
        acts: RefCell::default(),
        shared: RefCell::default(),
        is_of_drawing: IS_DRAWING.get(),
    }))
}

impl TextView {
    /// The first byte in view; `None` until something of the text is seen.
    pub fn place(&self) -> Option<u64> {
        self.number("place")
    }

    /// The number of the line at the top, while line numbers are shown and it is counted.
    pub fn line(&self) -> Option<u64> {
        self.number("line")
    }

    /// What the user or [`select`](Self::select) selected, in bytes of the file.
    pub fn selection(&self) -> Option<Range<u64>> {
        let news = self.0.news.borrow();
        let selection = news.get("selection")?;
        let end = |name: &str| selection.get(name).and_then(Value::as_u64);
        Some(end("from")?..end("to")?)
    }

    /// How the search goes, while the element has a [`search`](super::ShownView::search).
    pub fn search(&self) -> Option<TextSearch> {
        TextSearch::told(self.0.news.borrow().get("search")?)
    }

    /// While the lines before the one of [`go_to_line`](Self::go_to_line) are counted and that takes long: how far it is.
    pub fn counting(&self) -> Option<TextCounting> {
        let news = self.0.news.borrow();
        let percent = percent_of(news.get("counting")?);
        Some(TextCounting { percent })
    }

    /// Why the text cannot be read now; what is loaded stays.
    pub fn problem(&self) -> Option<String> {
        self.0.problem.borrow().clone()
    }

    fn number(&self, name: &str) -> Option<u64> {
        self.0.news.borrow().get(name)?.as_u64()
    }

    /// Goes to the next match, from the end back to the first one.
    pub fn find_next(&self) -> KeyAct {
        self.key_act("findNext")
    }

    pub fn find_previous(&self) -> KeyAct {
        self.key_act("findPrevious")
    }

    /// Ends what is searched or counted, also the way to a line; what was found stays.
    pub fn stop_search(&self) -> KeyAct {
        self.key_act("stopSearch")
    }

    /// Goes to a match by its number; the first one is 1, and a larger number than there are is the last one.
    pub fn find_match(&self, number: u64) -> TextAct {
        self.numbered(
            "A match",
            number,
            1,
            |number| json!({ "do": "findMatch", "number": number }),
        )
    }

    /// Goes to a byte of the file.
    pub fn go_to(&self, byte: u64) -> TextAct {
        self.numbered(
            "A byte",
            byte,
            0,
            |byte| json!({ "do": "goTo", "byte": byte }),
        )
    }

    /// Goes to a line by its number; the first one is 1, and past the end it is the last one. It answers where that was once the view is
    /// there, and fails with the code `CANCELLED` when the user or the plugin went elsewhere first or the view left the screen, which the user is
    /// not told, and with `IO_ERROR` when the line cannot be read. `open` must not wait for it: the view is drawn after it.
    pub fn go_to_line(&self, line: u64) -> LineAct {
        LineAct(self.numbered(
            "A line",
            line,
            1,
            |line| json!({ "do": "goToLine", "line": line }),
        ))
    }

    pub fn go_to_end(&self) -> KeyAct {
        self.key_act("goToEnd")
    }

    /// Selects bytes of the file without going there; `None` selects nothing.
    pub fn select(&self, range: impl Into<Option<Range<u64>>>) -> TextAct {
        match range.into() {
            None => self.act(json!({ "do": "select", "range": null })),
            Some(Range { start, end }) => self.numbered(
                "A byte",
                start.max(end),
                0,
                |_| json!({ "do": "select", "range": { "from": start, "to": end } }),
            ),
        }
    }

    pub(super) fn key_act(&self, name: &'static str) -> KeyAct {
        self.key(json!({ "do": name }))
    }

    /// `act`: `ScreenKeyAct` of the contracts without its view.
    pub(super) fn key(&self, act: Value) -> KeyAct {
        let view = self.clone();
        KeyAct { view, act }
    }

    /// What fdash told last of a text to edit.
    pub(super) fn edit(&self) -> Ref<'_, Value> {
        self.0.edit.borrow()
    }

    pub(super) fn told(&self, name: &str) -> Option<Value> {
        self.0.news.borrow().get(name).cloned()
    }

    fn act(&self, act: Value) -> TextAct {
        TextAct {
            view: self.clone(),
            act: Ok(act),
        }
    }

    fn numbered(
        &self,
        what: &str,
        number: u64,
        least: u64,
        act: impl FnOnce(u64) -> Value,
    ) -> TextAct {
        let view = self.clone();
        let act = match (least..=MOST_NUMBER).contains(&number) {
            true => Ok(act(number)),
            false => Err(Error::new(format!(
                "{what} is a whole number from {least} on, not {number}"
            ))),
        };
        TextAct { view, act }
    }
}

/// The largest that every reader of JSON has exactly.
const MOST_NUMBER: u64 = (1 << 53) - 1;

/// Something to do with a view: a handler answers it, or work waits for it.
#[must_use = "nothing happens until the handler answers it, or work has `.await?` after it"]
pub struct TextAct {
    view: TextView,
    act: Result<Value>,
}

impl TextAct {
    fn ask(self, arrival: Option<Rc<Arrival>>) -> Result {
        let act = self.act?;
        let inner = &self.view.0;
        inner.acts.borrow_mut().push(Asked { act, arrival });
        if let Some(shared) = &*inner.shared.borrow() {
            shared.borrow_mut().timers.once(0, Due::Call);
        }
        Ok(())
    }
}

impl IntoFuture for TextAct {
    type Output = Result;
    type IntoFuture = std::future::Ready<Result>;

    fn into_future(self) -> Self::IntoFuture {
        std::future::ready(self.ask(None))
    }
}

impl<S: 'static> Handled<S> for TextAct {
    fn into_work(self) -> Work<S> {
        self.ask(None).map_or_else(Work::failed, |()| Work::NOTHING)
    }
}

/// Something to do with a view that needs no choice: a button or Enter in a field does it without the plugin (`.does(view.find_next())`),
/// a handler answers it, or work waits for it.
#[must_use = "nothing happens until a button has it with `.does(...)`, the handler answers it, or work has `.await?` after it"]
pub struct KeyAct {
    view: TextView,
    act: Value,
}

impl KeyAct {
    /// `ScreenKeyAct` of the contracts. `number`: that of its view.
    pub(crate) fn tell(&self, number: impl FnOnce(&TextView) -> u64) -> Value {
        let mut act = self.act.clone();
        if let Some(says) = act.as_object_mut() {
            says.insert("view".to_owned(), number(&self.view).into());
        }
        act
    }

    fn into_act(self) -> TextAct {
        self.view.act(self.act)
    }
}

impl IntoFuture for KeyAct {
    type Output = Result;
    type IntoFuture = std::future::Ready<Result>;

    fn into_future(self) -> Self::IntoFuture {
        self.into_act().into_future()
    }
}

impl<S: 'static> Handled<S> for KeyAct {
    fn into_work(self) -> Work<S> {
        self.into_act().into_work()
    }
}

/// Going to a line: a handler answers it, or work waits until the view is there.
#[must_use = "nothing happens until the handler answers it, or work has `.await?` after it"]
pub struct LineAct(TextAct);

impl IntoFuture for LineAct {
    type Output = Result<TextLine>;
    type IntoFuture = LocalFuture<Result<TextLine>>;

    fn into_future(self) -> Self::IntoFuture {
        let arrival = Rc::<Arrival>::default();
        let view = self.0.view.clone();
        if let Some(shared) = &*view.0.shared.borrow() {
            shared.borrow_mut().waits_for_text(&arrival);
        }
        let asked = self.0.ask(Some(Rc::clone(&arrival)));
        Box::pin(async move {
            asked?;
            let line = std::future::poll_fn(|context| arrival.poll(context.waker())).await;
            // What the work does next may change something.
            if let Some(shared) = &*view.0.shared.borrow() {
                shared.borrow_mut().redraw_soon();
            }
            line
        })
    }
}

impl<S: 'static> Handled<S> for LineAct {
    fn into_work(self) -> Work<S> {
        let line = self.into_future();
        Work::new(async move |_| line.await.map(drop))
    }
}

/// The code of a way to a line that ended early.
const CANCELLED: &str = "CANCELLED";

/// Where the answer to going to a line comes in.
#[derive(Default)]
pub(crate) struct Arrival {
    line: RefCell<Option<Result<TextLine>>>,
    /// fdash was asked.
    pub is_sent: Cell<bool>,
    waker: RefCell<Option<Waker>>,
}

impl Arrival {
    /// It leads nowhere any more.
    pub fn cancel(&self, why: &str) {
        self.answer(Err(Error::coded(why, Some(CANCELLED))));
    }

    pub fn answer(&self, answer: Result<Value>) {
        let line = answer.and_then(|answer| {
            let number = |name: &str| answer.get(name).and_then(Value::as_u64);
            let lines = number("lines");
            let line = number("line").map(|line| TextLine { line, lines });
            line.ok_or_else(|| Error::new("fdash did not say which line it is"))
        });
        // Whoever went elsewhere knows that.
        let line = line.map_err(|mut error| {
            error.is_overtaken = error.code() == Some(CANCELLED);
            error
        });
        self.line.replace(Some(line));
        if let Some(waker) = self.waker.take() {
            waker.wake();
        }
    }

    fn poll(&self, waker: &Waker) -> Poll<Result<TextLine>> {
        if let Some(line) = self.line.take() {
            return Poll::Ready(line);
        }
        self.waker.replace(Some(waker.clone()));
        Poll::Pending
    }
}

impl TextView {
    /// What the element says of the text.
    pub(crate) fn source(&self) -> Result<Value, String> {
        self.is_kept()?;
        self.0.text.source()
    }

    /// Whether it outlives the drawing, or what the author has to do for that.
    pub(crate) fn is_kept(&self) -> Result<(), String> {
        match self.0.is_of_drawing {
            true => {
                Err("Make a view of a text in `open`, not while the screen is drawn".to_owned())
            }
            false => Ok(()),
        }
    }

    /// It is on the screen that is told next: what waits, to be sent with it.
    pub(crate) fn shown(&self, by: &SharedCell) -> Vec<Asked> {
        self.0.shared.replace(Some(Rc::clone(by)));
        self.0.acts.take()
    }

    /// `message`: `textView` of the contracts.
    pub(crate) fn hear(&self, message: &Value) {
        if let Some(news) = message.get("news") {
            self.0.news.replace(news.clone());
            self.0.text.hear(news);
        }
        if let Some(edit) = message.get("edit") {
            self.0.edit.replace(edit.clone());
            // One that is edited has no news of a view.
            if edit.get("lineEnd").is_some() {
                self.0.news.take();
            }
        }
        let problem = message.get("problem").and_then(Value::as_str);
        self.0.problem.replace(problem.map(str::to_owned));
    }
}

/// The numbers of the views that a screen showed, in the order it showed them first: an opened again screen gives the same view the same
/// one.
#[derive(Default)]
pub(crate) struct ViewNumbers {
    all: Vec<(std::rc::Weak<Inner>, u64)>,
    last: u64,
}

impl ViewNumbers {
    pub fn of(&mut self, view: &TextView) -> u64 {
        self.all.retain(|(known, _)| known.strong_count() > 0);
        let mut known = self.all.iter();
        if let Some((_, number)) = known.find(|(known, _)| known.as_ptr() == Rc::as_ptr(&view.0)) {
            return *number;
        }
        self.last += 1;
        self.all.push((Rc::downgrade(&view.0), self.last));
        self.last
    }
}
