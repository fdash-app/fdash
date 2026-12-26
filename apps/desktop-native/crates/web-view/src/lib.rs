//! A web view of the system as a part of a window that something else draws: WebView2 on Windows, WebKit on Linux.
//! It loads nothing from the network. Every request of a page is an event whose answer the app gives.
//!
//! On Windows it is a window of the system above the drawing of the app (`WS_CHILD`). What the app draws in its place is
//! hidden, so the app moves it ([`WebView::place`]), cuts holes for what lies over it ([`WebView::cut`]) or hides it.
//! On Linux it has no window: the app draws its pictures ([`WebViewEvent::Picture`]), or the compositor lays them below
//! the app's window, and the app hands it the mouse and the keys (docs/progress/native-web-view-linux.md).

#[cfg(target_os = "linux")]
mod linux;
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
