//! What a web view and its app tell each other.

use std::path::PathBuf;

use crate::Responder;

/// A rectangle in pixels of the screen, from the corner of what it is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

pub struct WebViewOptions {
    /// Where the web view keeps its files. Its processes belong to this folder.
    pub user_data: PathBuf,
    /// The only origin a page may come from, such as `https://fdash.localhost`.
    pub origin: String,
    /// What is seen until a page draws: red, green, blue.
    pub background: [u8; 3],
    pub is_dark: bool,
    pub place: Place,
    /// Pixels of the screen for one of a page.
    pub scale: f64,
    /// The keys that the app wants even while a page has the focus. The page does not get them.
    pub is_app_key: Box<dyn Fn(&Key) -> bool>,
    /// The page lies below what the app draws, whose window has to be transparent in its place. Linux: with Wayland.
    /// Windows: only when GPUI draws above child windows (`vendor/gpui_renderer_d3d11`).
    pub is_below: bool,
    /// Windows, below the window: the page is a layer that gets its mouse, touch and pen from this crate, and has no
    /// window of the browser.
    pub is_layer: bool,
}

/// A finished picture of the page: rows of blue, green, red, alpha.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub bytes: Vec<u8>,
}

/// A key that went down in a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    /// The number of the key on Windows (`VK_...`).
    pub code: u16,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

/// Which way the focus leaves a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Leaving {
    Forwards,
    Backwards,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
}

/// What a page gets for a request.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Answer {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// Told on the thread that opened the web view, sometimes in the middle of a call to it: keep the event and act later.
pub enum WebViewEvent {
    /// It can load pages now.
    Ready,
    Requested(Request, Responder),
    /// A page of another origin was wanted, and refused.
    Refused(String),
    /// The page is loaded, or could not be, for a reason (`COREWEBVIEW2_WEB_ERROR_STATUS`).
    Loaded(Result<(), i32>),
    /// The page wanted to save a file, and may not.
    Download(String),
    /// What the page of the window itself posted, as JSON; a frame in it cannot reach this.
    Message(String),
    /// An app key went down.
    Key(Key),
    FocusCame,
    /// Tab went past the end of the page.
    FocusLeaves(Leaving),
    FocusWent,
    /// Linux: what to draw in the place of the page. The next one comes after `WebView::drawn`.
    Picture(Picture),
    /// Linux: the pointer over the page looks like this, by its name in CSS.
    Cursor(String),
    /// Linux: a text field of the page has the focus, with its caret in the page, or none has it any more.
    Typing(Option<Place>),
    /// Linux: the process of the page ended. Loading starts another one.
    Crashed(String),
    /// A process of the web view ended, or it could not start.
    Failed(String),
}
