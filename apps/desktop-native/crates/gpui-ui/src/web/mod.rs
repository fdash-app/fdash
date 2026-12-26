//! The pages of plugins in the window: one web view for each page the model keeps, in the place its panel gives it. The
//! web view draws above everything the app draws, so what lies over a page is cut out of it, and below a dialog the page
//! is a picture. What a page means and may do is decided in the app model.

mod look;
mod over;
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
use gpui::{Bounds, Context, Entity, Pixels, RenderImage, Subscription, Task, Window};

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
    is_below_dialog: bool,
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
    pub fn new(shell: Entity<Shell>, look: Look, cx: &mut Context<Self>) -> Self {
        let wishes = cx.subscribe(&shell, |layer, _, wish: &PageWish, cx| {
            layer.grant(wish, cx)
        });
        let layer = Self {
            shell,
            look,
            browsers: HashMap::new(),
            over: Rc::default(),
            is_below_dialog: false,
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
        let done = match wish {
            PageWish::Post { page, message } => {
                let browser = self.browsers.get(page);
                browser.map(|browser| (*page, browser.view.post(message)))
            }
            PageWish::Focus(page) => {
                let browser = self.browsers.get(page);
                browser
                    .map(|browser| (*page, browser.view.focus(fdash_web_view::Leaving::Forwards)))
            }
            PageWish::FocusApp => {
                let mut browsers = self.browsers.iter();
                browsers
                    .next()
                    .map(|(page, browser)| (*page, browser.view.unfocus()))
            }
        };
        if let Some((page, Err(error))) = done {
            self.fail(page, error, cx);
        }
    }

    /// The browser is of no use any more.
    fn fail(&mut self, page: u64, error: String, cx: &mut Context<Self>) {
        self.browsers.remove(&page);
        self.send(page, PageAct::Failed(error), cx);
    }

    /// Opens, hides and ends web views as the model wants it now.
    pub fn follow(&mut self, window: &Window, cx: &mut Context<Self>) {
        let model = &self.shell.read(cx).model;
        let pages = model.pages();
        let is_below_dialog = model.dialog().is_some();
        self.browsers
            .retain(|id, _| pages.iter().any(|page| page.id == *id));
        for page in pages {
            if let Some(browser) = self.browsers.get_mut(&page.id) {
                browser.page = page;
            } else if !page.has_failed {
                self.open(page, window, cx);
            }
        }
        if self.is_below_dialog != is_below_dialog {
            self.is_below_dialog = is_below_dialog;
            self.cover(cx);
        }
        for browser in self.browsers.values_mut() {
            if browser.is_shown && !browser.is_wanted() {
                browser.show(false);
            }
        }
    }

    fn open(&mut self, page: PageView, window: &Window, cx: &mut Context<Self>) {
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
            is_below: false,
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
            view,
            page,
            stage: Stage::default(),
            is_shown: true,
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
            if !browser.is_shown && browser.is_wanted() {
                browser.show(true);
            }
        }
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
