//! A web view with what the app has to do for it: its place in the drawing, its requests to the core, the frame host of
//! its page and the holes for what lies over it.

mod guard;
#[cfg(target_os = "linux")]
mod input;
#[cfg(target_os = "linux")]
mod pictures;
mod served;
mod told;

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use fdash_core_link::CoreLink;
use fdash_web_view::{Key, Leaving, Place, WebView, WebViewOptions};
use futures::StreamExt as _;
use futures::channel::{mpsc, oneshot};
use gpui::{
    Bounds, Context, EventEmitter, Image, ImageFormat, IntoElement, ObjectFit, ParentElement as _,
    Pixels, Render, Styled as _, StyledImage as _, Task, Window, canvas, div, img,
    prelude::FluentBuilder as _,
};

use crate::frame_host::FrameHost;
use crate::look::Look;
use crate::pages::ORIGIN;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// A page of a plugin: its id and the file it shows.
    Plugin(&'static str, &'static str),
    /// A PDF in the viewer of the browser itself, with the headers of the core or without its sandbox.
    Pdf(&'static str, bool),
    Probe,
}

/// What the app hears from it.
pub enum FromWeb {
    Key(Key),
    PageKey(String),
    Leaves(Leaving),
    Log(String),
}

pub struct WebArea {
    core: Rc<CoreLink>,
    user_data: PathBuf,
    is_app_key: fn(&Key) -> bool,
    look: Look,
    view: Option<WebView>,
    host: Option<FrameHost>,
    shown: Option<Shown>,
    opened: Instant,
    place: Rc<Cell<(Place, f64)>>,
    picture: Option<Arc<Image>>,
    pub has_focus: bool,
    rests: bool,
    /// Whether the compositor lays the page below the window, which leaves its place free then.
    pub is_below: bool,
    /// Whether the page asked for anything since it was to load, and how often it was begun again.
    pub guard: guard::Guard,
    #[cfg(target_os = "linux")]
    own: pictures::Own,
    _events: Task<()>,
}

impl EventEmitter<FromWeb> for WebArea {}

impl WebArea {
    pub fn new(
        core: Rc<CoreLink>,
        user_data: PathBuf,
        look: Look,
        is_app_key: fn(&Key) -> bool,
        #[cfg(target_os = "linux")] own: pictures::Own,
    ) -> Self {
        Self {
            core,
            user_data,
            is_app_key,
            look,
            view: None,
            host: None,
            shown: None,
            opened: Instant::now(),
            place: Rc::default(),
            picture: None,
            has_focus: false,
            rests: false,
            is_below: std::env::var_os("FDASH_WEB_BELOW").is_some(),
            guard: guard::Guard::default(),
            #[cfg(target_os = "linux")]
            own,
            _events: Task::ready(()),
        }
    }

    fn log(&self, text: &str, cx: &mut Context<Self>) {
        let ms = self.opened.elapsed().as_millis();
        cx.emit(FromWeb::Log(format!("web +{ms} ms: {text}")));
    }

    pub fn open(&mut self, shown: Shown, window: &Window, cx: &mut Context<Self>) {
        self.guard.is_new_page();
        self.start(shown, window, cx);
    }

    fn start(&mut self, shown: Shown, window: &Window, cx: &mut Context<Self>) {
        self.close(cx);
        self.shown = Some(shown);
        self.opened = Instant::now();
        let (told, mut events) = mpsc::unbounded();
        let (place, scale) = self.place.get();
        let options = WebViewOptions {
            user_data: self.user_data.clone(),
            origin: ORIGIN.to_owned(),
            background: self.look.background,
            is_dark: self.look.is_dark,
            place,
            scale,
            is_app_key: Box::new(self.is_app_key),
            is_below: self.is_below,
            // Windows: `window` leaves the browser its own window below what GPUI draws.
            is_layer: std::env::var_os("FDASH_WEB_BELOW").is_some_and(|way| way != "window"),
        };
        let opened = WebView::open(window, options, move |event| {
            // Nobody listens once the area is gone.
            let _ = told.unbounded_send(event);
        });
        match opened {
            Ok(view) => {
                self.view = Some(view);
                self.watch(guard::STARTS, window, cx);
            }
            Err(error) => self.log(&error, cx),
        }
        self._events = cx.spawn(async move |area, cx| {
            while let Some(event) = events.next().await {
                if area.update(cx, |area, cx| area.heard(event, cx)).is_err() {
                    return;
                }
            }
        });
        cx.notify();
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.view = None;
        self.host = None;
        self.shown = None;
        self.picture = None;
        self.has_focus = false;
        self.rests = false;
        #[cfg(target_os = "linux")]
        self.forget_picture(cx);
        cx.notify();
    }

    /// Hides the page as a tab in the background would be, or shows it again.
    pub fn rest(&mut self, cx: &mut Context<Self>) {
        let Some(view) = &self.view else {
            return;
        };
        self.rests = !self.rests;
        if !self.rests {
            self.act("wake", view.resume().and_then(|()| view.show(true)), cx);
            return self.log("awake again", cx);
        }
        let (told, rests) = oneshot::channel();
        let resting = view.show(false).and_then(|()| {
            view.suspend(move |rests| {
                let _ = told.send(rests);
            })
        });
        self.act("rest", resting, cx);
        cx.spawn(async move |area, cx| {
            let rests = rests.await;
            let _ = area.update(cx, |area, cx| area.log(&format!("rests: {rests:?}"), cx));
        })
        .detach();
    }

    pub fn view(&self) -> Option<&WebView> {
        self.view.as_ref()
    }

    fn act(&self, what: &str, result: Result<(), String>, cx: &mut Context<Self>) {
        if let Err(error) = result {
            self.log(&format!("{what} failed: {error}"), cx);
        }
    }

    pub fn dress(&mut self, look: Look, cx: &mut Context<Self>) {
        self.look = look;
        if let Some(view) = &self.view {
            self.act(
                "dress",
                view.dress(self.look.background, self.look.is_dark),
                cx,
            );
        }
        let theme = self.look.tokens.clone();
        if let Some(message) = self.host.as_mut().map(|host| host.dress(theme)) {
            self.post(&message, cx);
        }
        cx.notify();
    }

    /// `false` while something of the app lies over the page and wants the mouse alone.
    pub fn take_mouse(&self, takes: bool) {
        if let Some(view) = &self.view {
            view.take_mouse(takes);
        }
    }

    /// Cuts holes for what lies over it, in pixels of the window.
    pub fn cut(&self, over: &[Place]) {
        let (own, _) = self.place.get();
        let holes: Vec<_> = over
            .iter()
            .map(|place| Place {
                x: place.x - own.x,
                y: place.y - own.y,
                ..*place
            })
            .collect();
        if let Some(view) = &self.view {
            view.cut(&holes);
        }
    }

    /// Puts a picture in its place, so that anything can lie over it; `false` brings the page back.
    pub fn freeze(&mut self, is_frozen: bool, cx: &mut Context<Self>) {
        let Some(view) = &self.view else {
            return;
        };
        if !is_frozen {
            self.picture = None;
            self.act("show", view.show(true), cx);
            cx.notify();
            return;
        }
        let asked = Instant::now();
        let (told, taken) = oneshot::channel();
        let taking = view.picture(move |picture| {
            let _ = told.send(picture);
        });
        self.act("picture", taking, cx);
        cx.spawn(async move |area, cx| {
            let Ok(Ok(bytes)) = taken.await else {
                return;
            };
            let _ = area.update(cx, |area, cx| {
                let (ms, size) = (asked.elapsed().as_millis(), bytes.len());
                area.log(&format!("picture of {size} bytes took {ms} ms"), cx);
                area.picture = Some(Arc::new(Image::from_bytes(ImageFormat::Png, bytes)));
                if let Some(view) = &area.view {
                    area.act("hide", view.show(false), cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn focus(&mut self, way: Leaving, window: &mut Window, cx: &mut Context<Self>) {
        if cfg!(target_os = "linux") {
            self.enter(window, cx);
        } else if let Some(view) = &self.view {
            self.act("focus", view.focus(way), cx);
        }
        self.post(&FrameHost::focus_enters(), cx);
    }

    /// The keyboard goes back to the app.
    pub fn leave(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = &self.view {
            let _ = view.unfocus();
        }
        // Windows tells it by an event.
        self.has_focus &= !cfg!(target_os = "linux");
        cx.notify();
    }

    fn post(&self, message: &str, cx: &mut Context<Self>) {
        if let Some(view) = &self.view {
            self.act("post", view.post(message), cx);
        }
    }
}

pub fn place_of(bounds: Bounds<Pixels>, scale: f32) -> Place {
    #[expect(clippy::cast_possible_truncation, reason = "pixels of a screen")]
    let pixels = |length: Pixels| (length.as_f32() * scale).round() as i32;
    let (left, top) = (pixels(bounds.left()), pixels(bounds.top()));
    Place {
        x: left,
        y: top,
        // From edge to edge, so that rounding leaves no gap.
        width: pixels(bounds.right()) - left,
        height: pixels(bounds.bottom()) - top,
    }
}

#[cfg(not(target_os = "linux"))]
impl WebArea {
    /// The page draws itself and takes its input.
    #[expect(clippy::unused_self, reason = "as on Linux")]
    fn over_the_page(&self, _: &Context<Self>) -> Option<gpui::Empty> {
        None
    }

    /// The system tells when the page has the focus.
    #[expect(clippy::unused_self, reason = "as on Linux")]
    fn enter(&mut self, _: &mut Window, _: &mut Context<Self>) {}
}

impl Render for WebArea {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let area = cx.weak_entity();
        let has_ground = !self.is_below || self.view.is_none();
        let place = Rc::clone(&self.place);
        div()
            .size_full()
            .relative()
            .when(has_ground, |area| area.bg(self.look.background_color()))
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let scale = window.scale_factor();
                        let new = (place_of(bounds, scale), f64::from(scale));
                        place.set(new);
                        let _ = area.update(cx, |area, _| {
                            if let Some(view) = &area.view {
                                let _ = view.place(new.0, new.1);
                            }
                        });
                    },
                    |_, (), _, _| (),
                )
                .absolute()
                .size_full(),
            )
            .children(
                self.picture
                    .clone()
                    .map(|picture| img(picture).size_full().object_fit(ObjectFit::Fill)),
            )
            .children(self.over_the_page(cx))
    }
}
