//! The pages of plugins in the window: one web view for each page the model keeps, in the place its panel gives it. What a
//! page means and may do is decided in the app model.
//!
//! A page lies below what the app draws, which leaves its place free (`below.rs`), so anything can lie over it. Where that
//! cannot be, Windows shows the page above the drawing and what lies over it is cut out (`over.rs`), and Linux gives us
//! its pictures to draw (`pictures.rs`). `FDASH_WEB_ABOVE` in the environment asks for that everywhere.

mod below;
mod guard;
#[cfg(target_os = "linux")]
mod input;
mod look;
mod over;
#[cfg(target_os = "linux")]
mod pictures;
mod relay;
mod served;
mod told;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use fdash_app_model::image::Extent;
use fdash_app_model::page::PAGE_ORIGIN;
use fdash_app_model::view::PageView;
use fdash_app_model::{Event, PageAct};
use fdash_web_view::{Key, Place, WebView, WebViewOptions};
use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui::{
    AnyWindowHandle, Bounds, Context, Entity, Pixels, RenderImage, Subscription, Task, Window,
};

pub use below::ground;
pub use look::Look;
pub use over::{covering, stage};

use crate::shell::{PageWish, Shell};

/// Where a page is, in pixels of the window and in units of a page.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Stage {
    place: Place,
    scale: f64,
    size: Extent,
}

struct Browser {
    view: WebView,
    page: PageView,
    stage: Stage,
    is_shown: bool,
    /// Whether it lies below what the app draws.
    is_below: bool,
    guard: guard::Guard,
    #[cfg(target_os = "linux")]
    hand: input::Hand,
    /// The holes cut last, from the corner of the page.
    holes: Vec<Place>,
    /// The page as it was when a dialog came over it.
    picture: Option<Arc<RenderImage>>,
    /// Ends when the dialog is gone before the picture is there.
    picturing: Option<Task<()>>,
    _events: Task<()>,
}

pub struct WebLayer {
    shell: Entity<Shell>,
    look: Look,
    browsers: HashMap<u64, Browser>,
    /// What lay over the pages in the drawing under way, in pixels of the window.
    over: Rc<RefCell<Vec<Place>>>,
    /// The places of pages below the drawing under way, which stay free in it.
    free: Rc<RefCell<Vec<Place>>>,
    /// Closed, but part of the drawing on the screen until the next one.
    leaving: Vec<WebView>,
    is_below_dialog: bool,
    /// Whether a menu or a dialog wants the mouse alone.
    is_covered: bool,
    /// Whether the window lets pages below it be seen.
    is_window_free: bool,
    /// The page that gets the keys from us.
    #[cfg(target_os = "linux")]
    keyboard: Option<u64>,
    window: AnyWindowHandle,
    _wishes: Subscription,
}

/// Keys the browser would keep: Alt for its menu, and two that give the focus back when a page no longer answers.
fn is_app_key(key: &Key) -> bool {
    key.code == ALT || (matches!(key.code, F6 | F10) && !key.ctrl && !key.alt && !key.shift)
}

const ALT: u16 = 0x12;
const F6: u16 = 0x75;
const F10: u16 = 0x79;

impl WebLayer {
    pub fn new(shell: Entity<Shell>, look: Look, window: &Window, cx: &mut Context<Self>) -> Self {
        // The window takes its parts along without a word to the browser, whose processes would live on for up to 40 s.
        let layer = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            let _ = layer.update(cx, |layer, _| layer.close());
            true
        });
        let wishes = cx.subscribe(&shell, |layer, _, wish: &PageWish, cx| {
            layer.grant(wish, cx)
        });
        let layer = Self {
            shell,
            look,
            browsers: HashMap::new(),
            over: Rc::default(),
            free: Rc::default(),
            leaving: Vec::new(),
            is_below_dialog: false,
            is_covered: false,
            is_window_free: false,
            #[cfg(target_os = "linux")]
            keyboard: None,
            window: window.window_handle(),
            _wishes: wishes,
        };
        layer.tell_look(cx);
        layer
    }

    fn send(&self, page: u64, act: PageAct, cx: &mut Context<Self>) {
        self.tell(Event::Page { page, act }, cx);
    }

    fn tell(&self, event: Event, cx: &mut Context<Self>) {
        self.shell.update(cx, |shell, cx| shell.send(event, cx));
    }

    fn grant(&mut self, wish: &PageWish, cx: &mut Context<Self>) {
        match wish {
            PageWish::Post { page, message } => {
                let browser = self.browsers.get(page);
                if let Some(Err(error)) = browser.map(|browser| browser.view.post(message)) {
                    self.fail(*page, error, cx);
                }
            }
            PageWish::Focus(page) => self.enter(*page, cx),
            PageWish::FocusApp => self.leave(cx),
        }
    }

    /// The browser is of no use any more.
    fn fail(&mut self, page: u64, error: String, cx: &mut Context<Self>) {
        if let Some(browser) = self.browsers.remove(&page) {
            self.end(browser, cx);
        }
        self.send(page, PageAct::Failed(error), cx);
    }

    fn end(&mut self, browser: Browser, cx: &mut Context<Self>) {
        #[cfg(target_os = "linux")]
        browser.hand.shot.forget(cx);
        if let Some(picture) = browser.picture {
            cx.drop_image(picture, None);
        }
        if browser.is_below {
            self.leaving.push(browser.view);
        }
    }

    /// Opens, hides and ends web views as the model wants it now.
    pub fn follow(&mut self, window: &Window, cx: &mut Context<Self>) {
        let model = &self.shell.read(cx).model;
        let pages = model.pages();
        let is_below_dialog = model.dialog().is_some();
        self.is_covered = is_below_dialog || model.menu_place().is_some();
        let gone = self
            .browsers
            .extract_if(|id, _| !pages.iter().any(|page| page.id == *id));
        for (_, browser) in gone.collect::<Vec<_>>() {
            self.end(browser, cx);
        }
        for page in pages {
            if let Some(browser) = self.browsers.get_mut(&page.id) {
                browser.page = page;
            } else if !page.has_failed {
                self.open(page, guard::Guard::default(), window, cx);
            }
        }
        if self.is_below_dialog != is_below_dialog {
            self.is_below_dialog = is_below_dialog;
            self.cover(cx);
        }
        for browser in self.browsers.values_mut() {
            if browser.is_below {
                browser.view.take_mouse(!self.is_covered);
            } else if browser.is_shown && !browser.is_wanted() {
                browser.show(false);
            }
        }
        self.free_window(window);
    }

    /// Ends all web views.
    fn close(&mut self) {
        self.browsers.clear();
        self.leaving.clear();
    }

    fn open(
        &mut self,
        page: PageView,
        guard: guard::Guard,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(home) = self.shell.read(cx).web_home() else {
            return;
        };
        let id = page.id;
        let options = WebViewOptions {
            user_data: home.files.clone(),
            origin: PAGE_ORIGIN.to_owned(),
            background: self.look.background,
            is_dark: self.look.is_dark,
            place: Place::default(),
            scale: f64::from(window.scale_factor()),
            is_app_key: Box::new(is_app_key),
            is_below: std::env::var_os("FDASH_WEB_ABOVE").is_none(),
            is_layer: false,
        };
        let (told, mut events) = mpsc::unbounded();
        let opened = WebView::open(window, options, move |event| {
            // Nobody listens once the page is closed.
            let _ = told.unbounded_send(event);
        });
        let view = match opened {
            Ok(view) => view,
            Err(error) => return self.send(id, PageAct::Failed(error), cx),
        };
        let events = cx.spawn(async move |layer, cx| {
            while let Some(event) = events.next().await {
                let heard = layer.update(cx, |layer, cx| layer.heard(id, event, cx));
                if heard.is_err() {
                    return;
                }
            }
        });
        let browser = Browser {
            is_below: view.is_below(),
            view,
            page,
            stage: Stage::default(),
            is_shown: true,
            guard,
            #[cfg(target_os = "linux")]
            hand: input::Hand::default(),
            holes: Vec::new(),
            picture: None,
            picturing: None,
            _events: events,
        };
        self.browsers.insert(id, browser);
    }

    pub fn is_dark(&self) -> bool {
        self.look.is_dark
    }

    pub fn dress(&mut self, look: Look, cx: &mut Context<Self>) {
        self.look = look;
        for browser in self.browsers.values() {
            // A browser that ended tells so itself.
            let _ = browser.view.dress(self.look.background, self.look.is_dark);
        }
        self.tell_look(cx);
    }

    fn tell_look(&self, cx: &mut Context<Self>) {
        self.tell(Event::PageLook(self.look.tokens.clone()), cx);
    }

    /// The window moved: the lists that a page opens follow only when they are told.
    pub fn moved(&self) {
        for browser in self.browsers.values() {
            let _ = browser.view.moved();
        }
    }

    /// The panel gives a page this place now.
    fn placed(&mut self, page: u64, bounds: Bounds<Pixels>, scale: f32) {
        if let Some(browser) = self.browsers.get_mut(&page) {
            browser.stage = Stage {
                place: over::place_of(bounds, scale),
                scale: f64::from(scale),
                size: Extent::new(bounds.size.width.into(), bounds.size.height.into()),
            };
            let _ = browser.view.place(browser.stage.place, browser.stage.scale);
            if browser.is_below && browser.is_wanted() {
                self.free.borrow_mut().push(browser.stage.place);
            }
            if !browser.is_shown && browser.is_wanted() {
                browser.show(true);
            }
        }
    }
}

/// The browser's own window takes the mouse and the keys and tells when it has the focus. Without the focus a page is
/// still of use, so a browser that refuses it loses nothing.
#[cfg(not(target_os = "linux"))]
impl WebLayer {
    fn enter(&self, page: u64, _: &Context<Self>) {
        if let Some(browser) = self.browsers.get(&page) {
            // A page gets the focus only when nothing lies over it any more. A window without the mouse refuses it.
            browser.view.take_mouse(true);
            let _ = browser.view.focus(fdash_web_view::Leaving::Forwards);
        }
    }

    fn leave(&self, _: &Context<Self>) {
        if let Some(browser) = self.browsers.values().next() {
            let _ = browser.view.unfocus();
        }
    }

    /// Whether a page took the key.
    #[expect(clippy::unused_self, reason = "as on Linux")]
    pub fn key(&self, _: bool, _: &gpui::Keystroke, _: &Context<Self>) -> bool {
        false
    }
}

impl Browser {
    fn is_wanted(&self) -> bool {
        self.page.side.is_some() && !self.page.has_failed && self.picture.is_none()
    }

    /// An error means that the browser ended, which it tells itself.
    fn show(&mut self, is_shown: bool) {
        self.is_shown = is_shown;
        let _ = self.view.show(is_shown);
    }
}
