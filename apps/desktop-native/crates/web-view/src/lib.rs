//! A web view of the system as a part of a window that something else draws: WebView2 on Windows, nothing elsewhere yet.
//! It loads nothing from the network. Every request of a page is an event whose answer the app gives.
//!
//! It is a window of the system above the drawing of the app (`WS_CHILD`). What the app draws in its place is hidden, so
//! the app moves it ([`WebView::place`]), cuts holes for what lies over it ([`WebView::cut`]) or hides it.

#[cfg(any(windows, test))]
mod rules;
mod types;
#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "calls of the system and of COM, each block with its reason"
)]
mod windows;

#[cfg(not(windows))]
mod none;

#[cfg(not(windows))]
pub use none::{Responder, WebView};
pub use types::{Answer, Key, Leaving, Place, Request, WebViewEvent, WebViewOptions};
#[cfg(windows)]
pub use windows::{Responder, WebView};
