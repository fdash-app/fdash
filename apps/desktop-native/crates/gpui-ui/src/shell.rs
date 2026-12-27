//! Everything between the app model and the world: the core's process, the clock, the clipboard and the stored
//! session.

use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use fdash_app_model::{App as Model, CoreCall, Effect, Event, Setup, ThemeChoice};
use fdash_core_link::{CoreLink, CoreSetup};
use fdash_json::Json;
use futures::StreamExt as _;
use futures::channel::mpsc::unbounded;
use gpui::{AppContext as _, ClipboardItem, Context, EventEmitter, Task};
use jiff::tz::TimeZone;

/// The tabs in a file of the app's data folder.
#[derive(Debug, Clone)]
pub struct StoredSession(PathBuf);

impl StoredSession {
    pub fn of(setup: &CoreSetup) -> Self {
        Self(setup.state_dir.join("native-session.json"))
    }

    fn read(&self) -> Option<String> {
        std::fs::read_to_string(&self.0).ok()
    }

    /// Never leaves half a file: the new one takes the old one's place.
    fn write(&self, session: &str) -> std::io::Result<()> {
        let new = self.0.with_extension("new");
        std::fs::write(&new, session)?;
        std::fs::rename(new, &self.0)
    }
}

/// What the model wants of the core.
#[derive(Debug, Clone, PartialEq)]
pub enum CoreAsk {
    Call {
        call: u64,
        key: String,
        request: CoreCall,
    },
    /// Nobody waits for the answer to that call any more.
    Cancel(u64),
}

/// What the model wants of the web view of a page.
#[derive(Debug, Clone, PartialEq)]
pub enum PageWish {
    /// Hands it a message, as JSON.
    Post {
        page: u64,
        message: String,
    },
    Focus(u64),
    /// The keyboard goes back to the app.
    FocusApp,
}

impl EventEmitter<PageWish> for Shell {}

/// What the web views of pages need.
pub struct WebHome {
    pub core: Rc<CoreLink>,
    /// Where the browser keeps its files.
    pub files: PathBuf,
}

pub struct Shell {
    pub model: Model,
    /// Carries out the calls of the model.
    core: Box<dyn Fn(CoreAsk)>,
    web: Option<WebHome>,
    session: Option<StoredSession>,
    start: Instant,
    /// Ends when the model wants to hear of the time again.
    wake: Task<()>,
    saving: Task<()>,
}

impl Shell {
    /// Nothing is asked until [`Self::connect`].
    pub fn new(session: Option<StoredSession>) -> Result<Self, String> {
        let read = |text: &str| Json::parse(text).map_err(|error| error.to_string());
        let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let model = Model::new(Setup {
            commands: read(include_str!("../../../shared/commands.json"))?,
            texts: read(include_str!("../../../shared/texts.json"))?,
            zone: TimeZone::system(),
            run_id: format!(
                "{}-{}",
                std::process::id(),
                seconds.unwrap_or_default().as_millis()
            ),
            session: session.as_ref().and_then(StoredSession::read),
        })?;
        Ok(Self {
            model,
            core: Box::new(|_| ()),
            web: None,
            session,
            start: Instant::now(),
            wake: Task::ready(()),
            saving: Task::ready(()),
        })
    }

    /// Asks `core` instead of a process, as tests do; its answers come through [`Self::send`].
    pub fn ask(&mut self, core: impl Fn(CoreAsk) + 'static) {
        self.core = Box::new(core);
    }

    /// Starts the core. What it says is handled on the drawing thread, in the order it came.
    pub fn connect(&mut self, setup: &CoreSetup, cx: &Context<Self>) -> Result<(), String> {
        let (told, mut events) = unbounded();
        let link = CoreLink::start(setup, move |event| {
            // Nobody listens once the window is closed.
            let _ = told.unbounded_send(event);
        })?;
        let link = Rc::new(link);
        self.web = Some(WebHome {
            core: Rc::clone(&link),
            files: setup.state_dir.join("native-web-view"),
        });
        self.core = Box::new(move |ask| match ask {
            CoreAsk::Call { call, key, request } => link.call(call, key, request),
            CoreAsk::Cancel(call) => link.cancel(call),
        });
        cx.spawn(async move |shell, cx| {
            while let Some(event) = events.next().await {
                if shell.update(cx, |shell, cx| shell.send(event, cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
        Ok(())
    }

    /// Nothing without a core, as in tests.
    pub fn web_home(&self) -> Option<&WebHome> {
        self.web.as_ref()
    }

    pub fn now(&self) -> u64 {
        u64::try_from(self.start.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    pub fn send(&mut self, event: Event, cx: &mut Context<Self>) {
        for effect in self.model.handle(event, self.now()) {
            match effect {
                Effect::Call { call, key, request } => {
                    (self.core)(CoreAsk::Call { call, key, request });
                }
                Effect::Cancel(call) => (self.core)(CoreAsk::Cancel(call)),
                Effect::CopyText(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
                Effect::OpenLink(address) => cx.open_url(&address),
                Effect::SaveSession(session) => self.save(session, cx),
                Effect::PostToPage { page, message } => cx.emit(PageWish::Post { page, message }),
                Effect::FocusPage(page) => cx.emit(PageWish::Focus(page)),
                Effect::FocusApp => cx.emit(PageWish::FocusApp),
            }
        }
        self.wake_later(cx);
        cx.notify();
    }

    fn save(&mut self, session: String, cx: &Context<Self>) {
        if let Some(stored) = self.session.clone() {
            // One after the other, so the last one stays.
            let before = std::mem::replace(&mut self.saving, Task::ready(()));
            self.saving = cx.background_spawn(async move {
                before.await;
                // Without it the next start opens other tabs; nothing to do about it here.
                let _ = stored.write(&session);
            });
        }
    }

    fn wake_later(&mut self, cx: &Context<Self>) {
        self.wake = match self.model.next_wake() {
            None => Task::ready(()),
            Some(at) => {
                let left = Duration::from_millis(at.saturating_sub(self.now()));
                cx.spawn(async move |shell, cx| {
                    cx.background_executor().timer(left).await;
                    // The app may be closed by then.
                    let _ = shell.update(cx, |shell, cx| shell.send(Event::Tick, cx));
                })
            }
        };
    }

    pub fn theme(&self) -> ThemeChoice {
        self.model.theme()
    }
}

/// 32 random digits, which no page can guess.
pub fn random_word() -> Result<String, String> {
    use std::fmt::Write as _;
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|error| error.to_string())?;
    let mut word = String::with_capacity(32);
    for byte in bytes {
        // Writing to a text does not fail.
        let _ = write!(word, "{byte:02x}");
    }
    Ok(word)
}
