//! A browser can be ready and never ask for its page: seen once in 250 openings on Linux, cause unknown
//! (docs/progress/native-web-view-linux.md). Nothing tells of an error then, so a new browser begins again.

use std::time::Duration;

use gpui::Context;

use super::WebLayer;

/// From the order to load to the first request.
const ASKS: Duration = Duration::from_secs(5);
/// After that many new browsers the fault is no rare one, and the start limit of the page tells the user.
const TRIES: u32 = 2;

#[derive(Debug, Clone, Copy, Default)]
pub struct Guard {
    pub has_asked: bool,
    tries: u32,
}

impl Guard {
    /// The guard of the next browser, unless this one works or enough were tried.
    fn next(self) -> Option<Self> {
        (!self.has_asked && self.tries < TRIES).then_some(Self {
            has_asked: false,
            tries: self.tries + 1,
        })
    }
}

impl WebLayer {
    pub(super) fn watch(&self, page: u64, cx: &Context<Self>) {
        let Some(tries) = self.browsers.get(&page).map(|browser| browser.guard.tries) else {
            return;
        };
        let window = self.window;
        cx.spawn(async move |layer, cx| {
            cx.background_executor().timer(ASKS).await;
            // Window and page may be closed by then.
            let _ = window.update(cx, |_, window, cx| {
                layer.update(cx, |layer, cx| {
                    let guard = layer.browsers.get(&page).map(|browser| browser.guard);
                    let guard = guard.filter(|guard| guard.tries == tries);
                    if let Some(next) = guard.and_then(Guard::next)
                        && let Some(browser) = layer.browsers.remove(&page)
                    {
                        layer.open(browser.page, next, window, cx);
                    }
                })
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_browser_that_never_asks_is_replaced_twice() {
        let first = Guard::default();
        let third = first.next().and_then(Guard::next);
        assert!(third.is_some_and(|guard| guard.next().is_none()));
        let works = Guard {
            has_asked: true,
            ..first
        };
        assert!(works.next().is_none());
    }
}
