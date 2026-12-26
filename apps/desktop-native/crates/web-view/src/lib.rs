//! A web view of the system as a part of a window that something else draws: WebView2 on Windows, WebKit on Linux.
//! It loads nothing from the network. Every request of a page is an event whose answer the app gives.
//!
//! On Windows it is a window of the system. Above the drawing of the app it hides what the app draws in its place, so
//! the app cuts holes for what lies over it ([`WebView::cut`]). Below it (`WebViewOptions::is_below`) anything can lie
//! over it, and the app only says when it wants the mouse alone ([`WebView::take_mouse`]); GPUI has to draw above child
//! windows for that (docs/progress/native-web-view-windows.md).
//! On Linux it has no window: the app draws its pictures ([`WebViewEvent::Picture`]), or the compositor lays them below
//! the app's window, and the app hands it the mouse and the keys (docs/progress/native-web-view-linux.md).

#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(windows, test))]
mod rules;
mod types;
#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "calls of the system and of COM, each block with its reason"
)]
mod windows;

#[cfg(not(any(windows, target_os = "linux")))]
mod none;

#[cfg(target_os = "linux")]
pub use linux::{Modifiers, Pointer, PointerKind, Responder, WebView};
#[cfg(not(any(windows, target_os = "linux")))]
pub use none::{Responder, WebView};
pub use types::{Answer, Key, Leaving, Picture, Place, Request, WebViewEvent, WebViewOptions};
#[cfg(windows)]
pub use windows::{Responder, WebView};
