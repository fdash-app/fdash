//! The pages of plugins: their browsers, and what a panel says without one.

use super::{BodyView, PageView};
use crate::app::App;
use crate::page::{LiveFrame, PAGE_API, PageOption, encoded, theme_fragment};
use crate::place::last_name;
use crate::tab::{Tab, TabContent};
use crate::workspace::Side;

impl App {
    /// What a panel shows of a page's tab.
    pub(crate) fn page_body(&self, tab: &Tab) -> Option<BodyView> {
        if !tab.is_page() || !self.pages.are_known {
            return None;
        }
        if self.page_of(tab).is_none() {
            let key = if tab.is_file() {
                "viewers.missing"
            } else {
                "viewers.pageMissing"
            };
            return Some(BodyView::Notice {
                text: self.texts.get(key),
                detail: None,
            });
        }
        let (page, live) = self.live_page(&tab.id)?;
        let problem = || {
            let retry = self.texts.get("viewers.retry");
            (self.texts.get("viewers.pageFailed"), retry)
        };
        Some(BodyView::Page {
            page,
            problem: live.has_failed.then(problem),
        })
    }

    /// The pages to keep in a browser, shown or not; one that is no longer among them is to be ended.
    pub fn pages(&self) -> Vec<PageView> {
        let frames = self.pages.keeper.frames().iter();
        frames.filter_map(|frame| self.page_view(frame)).collect()
    }

    fn page_view(&self, frame: &LiveFrame) -> Option<PageView> {
        let page = self.pages.live.get(&frame.id)?;
        let tab = self.workspace.find(&frame.key.tab)?;
        let PageOption {
            plugin_id,
            plugin_version,
            page: file,
            title,
            ..
        } = &page.option;
        let file: Vec<_> = file.split('/').map(encoded).collect();
        let look = self.pages.look.iter();
        let look = theme_fragment(look.map(|(name, value)| (name.as_str(), value.as_str())));
        let label = match &tab.content {
            TabContent::File { path, .. } => {
                let values = [("file", &*last_name(path)), ("viewer", title.as_str())];
                self.texts.fill("viewers.pageName", &values)
            }
            _ => title.clone(),
        };
        let shown = |side: &Side| self.workspace.panel(*side).active().id == tab.id;
        Some(PageView {
            id: frame.id,
            side: Side::BOTH.into_iter().find(shown),
            address: format!(
                "{PAGE_API}/plugins/{}/{}/assets/{}{look}",
                encoded(plugin_id),
                encoded(plugin_version),
                file.join("/"),
            ),
            label,
            has_failed: page.has_failed,
        })
    }
}
