//! Whether the keyboard is with a page or with the app.

use super::{App, Effect};
use crate::tab::TabId;

impl App {
    /// Gives the focus to the page the user works with, or takes it back. What did not come from the user changes the
    /// focus only when another part shall have it: the browser tells late that it has it.
    pub(super) fn settle_page_focus(&mut self, is_from_user: bool) {
        let active = self.workspace.active_tab().id.clone();
        self.pages.left = self.pages.left.take().filter(|left| *left == active);
        let wanted = self.page_for_focus(&active);
        let is_missing = is_from_user && wanted != self.pages.has_focus;
        if wanted != self.pages.wanted || is_missing {
            self.pages.wanted = wanted;
            self.effects.push(match wanted {
                Some(page) => Effect::FocusPage(page),
                None => Effect::FocusApp,
            });
        }
    }

    fn page_for_focus(&self, active: &TabId) -> Option<u64> {
        let is_app_busy = self.dialog.is_some()
            || self.menu.is_some()
            || self.path_edit.is_some()
            || self.are_jobs_open
            || self.pages.left.is_some();
        let (id, page) = self.live_page(active).filter(|_| !is_app_busy)?;
        (page.has_started() && !page.has_failed).then_some(id)
    }

    /// The page gives the focus back.
    pub(super) fn leave_page(&mut self, tab: TabId) {
        self.pages.left = Some(tab);
    }

    /// The page gets the focus again when it gave it back.
    pub(super) fn enter_page(&mut self) -> bool {
        self.pages.left.take().is_some()
    }

    /// Whether the user is in the page of a tab now, so that something it asked for may open over it.
    pub(super) fn is_in_page(&self, tab: &TabId) -> bool {
        let active = &self.workspace.active_tab().id;
        let has_focus = self.live_screen(tab).is_some()
            || self.pages.has_focus.is_some()
                && self.live_page(tab).map(|(id, _)| id) == self.pages.has_focus;
        let is_free = self.dialog.is_none() && self.menu.is_none();
        active == tab && has_focus && is_free
    }
}
