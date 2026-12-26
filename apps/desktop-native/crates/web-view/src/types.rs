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

impl Place {
    /// The pixels between edges given in units of the app, each rounded on its own, so that neighbours leave no gap.
    pub fn between(left: f32, top: f32, right: f32, bottom: f32, scale: f32) -> Self {
        #[expect(clippy::cast_possible_truncation, reason = "pixels of a screen")]
        let pixels = |length: f32| (length * scale).round() as i32;
        let (x, y) = (pixels(left), pixels(top));
        Self {
            x,
            y,
            width: pixels(right) - x,
            height: pixels(bottom) - y,
        }
    }

    /// The same place from the corner of `outer`, as [`crate::WebView::cut`] wants it.
    pub fn within(self, outer: Self) -> Self {
        Self {
            x: self.x - outer.x,
            y: self.y - outer.y,
            ..self
        }
    }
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
    /// The page shall lie below what the app draws, whose window has to be transparent in its place. Linux: only with
    /// Wayland; [`WebView::is_below`](crate::WebView::is_below) tells whether it does. Windows: only when GPUI draws
    /// above child windows (`vendor/gpui_renderer_d3d11`).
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

impl Request {
    /// Makes the asked range end after `most` bytes, one without an end too: an answer is one whole body in memory,
    /// and the browser asks for the rest. What is no range of this form stays for the core to judge.
    pub fn bound_range(&mut self, most: u64) {
        for (name, value) in &mut self.headers {
            if !name.eq_ignore_ascii_case("range") {
                continue;
            }
            if let Some(range) = bounded(value, most) {
                *value = range;
            }
        }
    }
}

fn bounded(range: &str, most: u64) -> Option<String> {
    let (first, last) = range.strip_prefix("bytes=")?.split_once('-')?;
    let first: u64 = first.parse().ok()?;
    let end = first.saturating_add(most.saturating_sub(1));
    let last = match last {
        "" => end,
        last => last.parse::<u64>().ok()?.min(end),
    };
    Some(format!("bytes={first}-{last}"))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_leave_no_gap_at_any_scale() {
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
            let left = Place::between(0.0, 10.3, 333.3, 400.7, scale);
            let right = Place::between(333.3, 10.3, 800.0, 400.7, scale);
            assert_eq!(left.x + left.width, right.x, "at {scale}");
            assert_eq!((left.y, left.height), (right.y, right.height));
        }
    }

    #[test]
    fn a_place_is_told_from_the_corner_of_the_web_view() {
        let place = |x, y| Place {
            x,
            y,
            width: 30,
            height: 40,
        };
        assert_eq!(place(110, 60).within(place(100, 80)), place(10, -20));
    }

    fn range(value: &str) -> String {
        let mut request = Request {
            method: "GET".to_owned(),
            url: String::new(),
            headers: vec![
                ("Accept".to_owned(), "bytes=0-".to_owned()),
                ("Range".to_owned(), value.to_owned()),
            ],
        };
        request.bound_range(100);
        assert_eq!(request.headers[0].1, "bytes=0-", "another header stays");
        request.headers.remove(1).1
    }

    #[test]
    fn a_range_ends_after_the_most_of_an_answer() {
        assert_eq!(range("bytes=0-"), "bytes=0-99");
        assert_eq!(range("bytes=50-1000"), "bytes=50-149");
        assert_eq!(range("bytes=50-60"), "bytes=50-60");
        let last = u64::MAX;
        assert_eq!(
            range(&format!("bytes={last}-")),
            format!("bytes={last}-{last}")
        );
    }

    #[test]
    fn what_is_no_plain_range_stays() {
        for value in [
            "bytes=-500",
            "bytes=0-9,20-29",
            "bytes=a-b",
            "items=0-9",
            "",
        ] {
            assert_eq!(range(value), value);
        }
    }
}
