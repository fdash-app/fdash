//! WebView2: a browser of the system in processes of its own, started with the first web view and ended with the last.

mod container;
mod events;
mod ground;
mod input;
mod layer;
mod requests;
mod start;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, COREWEBVIEW2_COLOR,
    COREWEBVIEW2_MOVE_FOCUS_REASON_NEXT, COREWEBVIEW2_MOVE_FOCUS_REASON_PREVIOUS,
    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK, COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
    ICoreWebView2, ICoreWebView2_3, ICoreWebView2_13, ICoreWebView2Controller,
    ICoreWebView2Controller2, ICoreWebView2Controller3,
};
use webview2_com::{CapturePreviewCompletedHandler, TrySuspendCompletedHandler};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Com::{IStream, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{HSTRING, Interface as _, Result};

use crate::{Leaving, Place, WebViewEvent, WebViewOptions};
use container::Container;
use ground::Ground;
use layer::Layer;
pub use requests::Responder;

/// The browser's side, there once it has started.
struct Browser {
    controller: ICoreWebView2Controller,
    view: ICoreWebView2,
}

struct State {
    container: Container,
    /// What is seen under a page below the window; elsewhere the app draws it.
    ground: Option<Ground>,
    /// Where the browser puts its picture when it has no window.
    layer: Option<Layer>,
    browser: RefCell<Option<Browser>>,
    /// What to set once the browser is there.
    size: Cell<(Place, f64)>,
    is_shown: Cell<bool>,
    look: Cell<([u8; 3], bool)>,
    is_closed: Cell<bool>,
    on_event: Rc<dyn Fn(WebViewEvent)>,
}

/// A web view. Dropped, it is gone from the window, and its processes end when it was the last one.
pub struct WebView {
    state: Rc<State>,
}

impl WebView {
    /// Comes back at once; [`WebViewEvent::Ready`] tells when pages can be loaded. `parent` must be a window of this
    /// thread and outlive the web view.
    pub fn open(
        parent: &impl HasWindowHandle,
        options: WebViewOptions,
        on_event: impl Fn(WebViewEvent) + 'static,
    ) -> std::result::Result<Self, String> {
        let handle = parent.window_handle().map_err(|error| error.to_string())?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return Err("This is no window of Windows.".to_owned());
        };
        let parent = HWND(std::ptr::with_exposed_provenance_mut(
            handle.hwnd.get().cast_unsigned(),
        ));
        let state = || {
            let container = Container::new(parent, options.place)?;
            let is_layer = options.is_below && options.is_layer;
            let ground = || Ground::new(container.window(), options.background);
            let state = Rc::new(State {
                ground: options.is_below.then(ground).transpose()?,
                layer: is_layer
                    .then(|| Layer::new(container.window()))
                    .transpose()?,
                container,
                browser: RefCell::default(),
                size: Cell::new((options.place, options.scale)),
                is_shown: Cell::new(true),
                look: Cell::new((options.background, options.is_dark)),
                is_closed: Cell::new(false),
                on_event: Rc::new(on_event),
            });
            start::start(&state, options)?;
            Result::Ok(state)
        };
        state().map(|state| Self { state }).map_err(text)
    }

    /// Whether the page lies below what the app draws.
    pub fn is_below(&self) -> bool {
        self.state.ground.is_some()
    }

    /// Loads a page of the origin; nothing before [`WebViewEvent::Ready`].
    pub fn load(&self, url: &str) -> std::result::Result<(), String> {
        // SAFETY: the text lives through the call.
        self.with(|browser| unsafe { browser.view.Navigate(&HSTRING::from(url)) })
    }

    /// Hands a JSON value to the page of the window (`chrome.webview`, event `message`).
    pub fn post(&self, json: &str) -> std::result::Result<(), String> {
        // SAFETY: the text lives through the call.
        self.with(|browser| unsafe { browser.view.PostWebMessageAsJson(&HSTRING::from(json)) })
    }

    /// Moves it to a place in the parent. `scale` is the scale of the parent.
    pub fn place(&self, place: Place, scale: f64) -> std::result::Result<(), String> {
        let before = self.state.size.replace((place, scale));
        if before == (place, scale) {
            return Ok(());
        }
        self.state.container.place(place).map_err(text)?;
        self.with(|browser| browser.size(place, scale))
    }

    /// Cuts holes, from the corner of the web view: there the app's drawing is seen and gets the mouse.
    pub fn cut(&self, holes: &[Place]) {
        self.state.container.cut(holes);
    }

    /// `false`: something of the app lies over the page, which gets no mouse then; the app gets it instead.
    pub fn take_mouse(&self, takes: bool) {
        self.state.container.enable(takes);
    }

    pub fn show(&self, is_shown: bool) -> std::result::Result<(), String> {
        self.state.is_shown.set(is_shown);
        self.state.container.show(is_shown);
        // SAFETY: a plain call.
        self.with(|browser| unsafe { browser.controller.SetIsVisible(is_shown) })
    }

    /// The window of the app moved: the lists a page opens as windows of their own follow only then.
    pub fn moved(&self) -> std::result::Result<(), String> {
        // SAFETY: a plain call.
        self.with(|browser| unsafe { browser.controller.NotifyParentWindowPositionChanged() })
    }

    /// The colours before a page draws, and what pages are told of light and dark.
    pub fn dress(&self, background: [u8; 3], is_dark: bool) -> std::result::Result<(), String> {
        self.state.look.set((background, is_dark));
        if let Some(ground) = &self.state.ground {
            ground.color(background).map_err(text)?;
        }
        self.with(|browser| browser.dress(background, is_dark))
    }

    /// Gives the keyboard to the page: to its first or its last element.
    pub fn focus(&self, way: Leaving) -> std::result::Result<(), String> {
        let reason = match way {
            Leaving::Forwards => COREWEBVIEW2_MOVE_FOCUS_REASON_NEXT,
            Leaving::Backwards => COREWEBVIEW2_MOVE_FOCUS_REASON_PREVIOUS,
        };
        // SAFETY: a plain call.
        self.with(|browser| unsafe { browser.controller.MoveFocus(reason) })
    }

    /// Gives the keyboard back to the app's window.
    pub fn unfocus(&self) -> std::result::Result<(), String> {
        self.state.container.focus_parent().map_err(text)
    }

    /// What the web view shows, as a PNG file.
    pub fn picture(
        &self,
        done: impl FnOnce(std::result::Result<Vec<u8>, String>) + 'static,
    ) -> std::result::Result<(), String> {
        self.with(|browser| {
            // SAFETY: the stream is ours and lives in the handler until the browser has written it.
            unsafe {
                let stream =
                    SHCreateMemStream(None).ok_or_else(windows::core::Error::from_thread)?;
                let written = stream.clone();
                let handler = CapturePreviewCompletedHandler::create(Box::new(move |result| {
                    done(result.and_then(|()| bytes_of(&written)).map_err(text));
                    Ok(())
                }));
                let format = COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG;
                browser.view.CapturePreview(format, &stream, &handler)
            }
        })
    }

    /// Lets the page rest while it is hidden; `done` hears whether it does.
    pub fn suspend(&self, done: impl FnOnce(bool) + 'static) -> std::result::Result<(), String> {
        self.with(|browser| {
            let handler = TrySuspendCompletedHandler::create(Box::new(move |result, rests| {
                done(result.is_ok() && rests);
                Ok(())
            }));
            // SAFETY: a plain call.
            unsafe { browser.view.cast::<ICoreWebView2_3>()?.TrySuspend(&handler) }
        })
    }

    pub fn resume(&self) -> std::result::Result<(), String> {
        // SAFETY: a plain call.
        self.with(|browser| unsafe { browser.view.cast::<ICoreWebView2_3>()?.Resume() })
    }

    /// The browser's first process, the parent of its others.
    pub fn browser_process(&self) -> Option<u32> {
        let browser = self.state.browser.borrow();
        let mut id = 0;
        // SAFETY: the number is written to a place of ours.
        unsafe { browser.as_ref()?.view.BrowserProcessId(&raw mut id) }.ok()?;
        Some(id)
    }

    /// Without a browser there is nothing to do yet: it starts with what the state says.
    fn with(&self, act: impl FnOnce(&Browser) -> Result<()>) -> std::result::Result<(), String> {
        match self.state.browser.borrow().as_ref() {
            Some(browser) => act(browser).map_err(text),
            None => Ok(()),
        }
    }
}

impl Drop for WebView {
    fn drop(&mut self) {
        self.state.is_closed.set(true);
        if let Some(browser) = self.state.browser.take() {
            // SAFETY: closed once. An error means that its processes are gone already.
            let _ = unsafe { browser.controller.Close() };
            input::forget(self.state.container.window());
        }
    }
}

impl Browser {
    fn size(&self, place: Place, scale: f64) -> Result<()> {
        let bounds = RECT {
            left: 0,
            top: 0,
            right: place.width,
            bottom: place.height,
        };
        // SAFETY: plain calls.
        unsafe {
            self.controller
                .cast::<ICoreWebView2Controller3>()?
                .SetRasterizationScale(scale)?;
            self.controller.SetBounds(bounds)
        }
    }

    fn dress(&self, [red, green, blue]: [u8; 3], is_dark: bool) -> Result<()> {
        let color = COREWEBVIEW2_COLOR {
            A: 255,
            R: red,
            G: green,
            B: blue,
        };
        // SAFETY: plain calls.
        unsafe {
            self.controller
                .cast::<ICoreWebView2Controller2>()?
                .SetDefaultBackgroundColor(color)?;
            let profile = self.view.cast::<ICoreWebView2_13>()?.Profile()?;
            profile.SetPreferredColorScheme(if is_dark {
                COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK
            } else {
                COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT
            })
        }
    }
}

#[expect(clippy::needless_pass_by_value, reason = "for map_err")]
fn text(error: windows::core::Error) -> String {
    error.to_string()
}

fn bytes_of(stream: &IStream) -> Result<Vec<u8>> {
    // SAFETY: the buffer is as long as the stream says, and only what was read stays.
    unsafe {
        let mut about = STATSTG::default();
        stream.Stat(&raw mut about, STATFLAG_NONAME)?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let mut bytes = vec![0; usize::try_from(about.cbSize).unwrap_or_default()];
        let length = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
        let mut read = 0;
        stream
            .Read(bytes.as_mut_ptr().cast(), length, Some(&raw mut read))
            .ok()?;
        bytes.truncate(read as usize);
        Ok(bytes)
    }
}
