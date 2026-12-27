//! WebKit in a process of its own, `fdash-web-engine`, which has no window. Its pictures come through shared memory.

#[expect(
    unsafe_code,
    reason = "GPUI's connection to the compositor is shared by its address"
)]
mod below;
mod heard;
mod keys;

use std::cell::{Cell, RefCell};
use std::os::fd::OwnedFd;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::rc::Rc;

use fdash_web_engine::{Look, Receiver, Sender, ToEngine, View};
pub use fdash_web_engine::{Modifiers, Pointer, PointerKind};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::{Answer, Key, Leaving, Place, WebViewEvent, WebViewOptions};
use below::Below;
use heard::Pictures;

pub struct Responder {
    id: u32,
    sender: Sender,
    is_answered: bool,
}

impl Responder {
    pub fn answer(mut self, answer: &Answer) -> Result<(), String> {
        self.is_answered = true;
        self.send(answer)
    }

    fn send(&self, answer: &Answer) -> Result<(), String> {
        let answer = fdash_web_engine::Answer {
            id: self.id,
            status: answer.status.into(),
            headers: answer.headers.clone(),
            body: answer.body.clone(),
        };
        tell(&self.sender, &ToEngine::Answer(answer))
    }
}

impl Drop for Responder {
    fn drop(&mut self) {
        if !self.is_answered {
            let _ = self.send(&Answer {
                status: 502,
                ..Answer::default()
            });
        }
    }
}

pub struct WebView {
    engine: RefCell<Child>,
    sender: Sender,
    below: Option<Below>,
    place: Cell<(Place, f64)>,
    is_app_key: Rc<dyn Fn(&Key) -> bool>,
}

impl WebView {
    /// `on_event` is told on a thread of the link: hand it over.
    pub fn open(
        parent: &(impl HasWindowHandle + HasDisplayHandle),
        options: WebViewOptions,
        on_event: impl Fn(WebViewEvent) + Send + 'static,
    ) -> Result<Self, String> {
        let text = |error: std::io::Error| error.to_string();
        let (ours, theirs) = fdash_web_engine::pair().map_err(text)?;
        let engine = Command::new(program()?)
            .stdin(Stdio::from(OwnedFd::from(theirs)))
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|error| format!("the web engine did not start: {error}"))?;
        let sender = Sender::new(ours.try_clone().map_err(text)?);
        // Without Wayland, or with a compositor that lacks something for it, the app draws the pictures.
        let below = options
            .is_below
            .then(|| Below::new(parent, options.background, sender.clone()));
        let below = below.and_then(Result::ok);
        let drawer = below.as_ref().map(Below::drawer);
        let answers = sender.clone();
        std::thread::spawn(move || {
            let mut link = Receiver::new(ours);
            let mut pictures = Pictures {
                memory: None,
                drawer,
                sender: answers,
            };
            while let Ok((message, beside)) = link.receive_from_engine() {
                pictures.heard(message, beside, &on_event);
            }
            on_event(WebViewEvent::Failed("the web engine ended".to_owned()));
        });
        let view = Self {
            engine: RefCell::new(engine),
            sender,
            below,
            place: Cell::new((options.place, options.scale)),
            is_app_key: Rc::from(options.is_app_key),
        };
        if let Some(below) = &view.below {
            below.place(options.place, options.scale);
        }
        let look = Look {
            background: options.background,
            is_dark: options.is_dark,
        };
        view.tell(&ToEngine::Open((
            view_of(options.place, options.scale),
            look,
        )))?;
        Ok(view)
    }

    fn tell(&self, message: &ToEngine) -> Result<(), String> {
        tell(&self.sender, message)
    }

    /// Whether the compositor lays the page below what the app draws. Otherwise the app draws its pictures.
    pub fn is_below(&self) -> bool {
        self.below.is_some()
    }

    pub fn load(&self, url: &str) -> Result<(), String> {
        self.tell(&ToEngine::Load(url.to_owned()))
    }

    pub fn post(&self, json: &str) -> Result<(), String> {
        self.tell(&ToEngine::Post(json.to_owned()))
    }

    pub fn place(&self, place: Place, scale: f64) -> Result<(), String> {
        let (before, old_scale) = self.place.replace((place, scale));
        if (before, old_scale) == (place, scale) {
            return Ok(());
        }
        if let Some(below) = &self.below {
            below.place(place, scale);
        }
        if (before.width, before.height, old_scale) == (place.width, place.height, scale) {
            return Ok(());
        }
        self.tell(&ToEngine::View(view_of(place, scale)))
    }

    /// Nothing to cut: what the app draws lies over the page.
    pub fn cut(&self, _: &[Place]) {}

    /// Nothing to do: the app gives the page its mouse.
    pub fn take_mouse(&self, _: bool) {}

    /// A hidden page below the window stays where it is: the app draws over it, or another page lies over it.
    pub fn show(&self, is_shown: bool) -> Result<(), String> {
        if let Some(below) = self.below.as_ref().filter(|_| is_shown) {
            below.raise();
        }
        self.tell(&ToEngine::Shown(is_shown))
    }

    pub fn moved(&self) -> Result<(), String> {
        Ok(())
    }

    pub fn dress(&self, background: [u8; 3], is_dark: bool) -> Result<(), String> {
        if let Some(below) = &self.below {
            below.color(background);
        }
        self.tell(&ToEngine::Look(Look {
            background,
            is_dark,
        }))
    }

    pub fn focus(&self, _: Leaving) -> Result<(), String> {
        self.tell(&ToEngine::Focus(true))
    }

    pub fn unfocus(&self) -> Result<(), String> {
        self.tell(&ToEngine::Focus(false))
    }

    /// Not needed: anything can lie over the page.
    pub fn picture(&self, _: impl FnOnce(Result<Vec<u8>, String>) + 'static) -> Result<(), String> {
        Ok(())
    }

    pub fn suspend(&self, done: impl FnOnce(bool) + 'static) -> Result<(), String> {
        done(true);
        Ok(())
    }

    pub fn resume(&self) -> Result<(), String> {
        Ok(())
    }

    pub fn browser_process(&self) -> Option<u32> {
        Some(self.engine.borrow().id())
    }

    /// The last picture is on the screen.
    pub fn drawn(&self) -> Result<(), String> {
        self.tell(&ToEngine::Drawn(0))
    }

    pub fn pointer(&self, pointer: Pointer) -> Result<(), String> {
        self.tell(&ToEngine::Pointer(pointer))
    }

    /// Pixels of the page to the right and down.
    pub fn scroll(
        &self,
        by: (f64, f64),
        at: (f64, f64),
        modifiers: Modifiers,
    ) -> Result<(), String> {
        self.tell(&ToEngine::Scroll((by.0, by.1, at.0, at.1, modifiers)))
    }

    /// A key by its name in GPUI and the sign it makes. `false` when the app wants it: the page does not get it.
    pub fn key(
        &self,
        is_down: bool,
        name: &str,
        sign: Option<&str>,
        modifiers: Modifiers,
    ) -> Result<bool, String> {
        let known = keys::of(name, sign, modifiers.shift);
        let key = Key {
            code: known.windows,
            ctrl: modifiers.ctrl,
            alt: modifiers.alt,
            shift: modifiers.shift,
        };
        if (self.is_app_key)(&key) {
            return Ok(false);
        }
        self.tell(&ToEngine::Key((is_down, known.sign, known.code, modifiers)))?;
        Ok(true)
    }

    /// What an input method made.
    pub fn text(&self, text: &str) -> Result<(), String> {
        self.tell(&ToEngine::Text(text.to_owned()))
    }
}

impl Drop for WebView {
    fn drop(&mut self) {
        let engine = self.engine.get_mut();
        // Its own processes end when it is gone.
        let _ = engine.kill();
        let _ = engine.wait();
    }
}

fn tell(sender: &Sender, message: &ToEngine) -> Result<(), String> {
    sender
        .send_to_engine(message, None)
        .map_err(|error| error.to_string())
}

fn view_of(place: Place, scale: f64) -> View {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a size on the screen"
    )]
    let size = |pixels: i32| (f64::from(pixels.max(1)) / scale).round().max(1.0) as u32;
    View {
        width: size(place.width),
        height: size(place.height),
        scale,
    }
}

/// Beside the app, or where `FDASH_WEB_ENGINE` says.
fn program() -> Result<PathBuf, String> {
    if let Some(named) = std::env::var_os("FDASH_WEB_ENGINE") {
        return Ok(named.into());
    }
    let own = std::env::current_exe().map_err(|error| error.to_string())?;
    Ok(own.with_file_name("fdash-web-engine"))
}
