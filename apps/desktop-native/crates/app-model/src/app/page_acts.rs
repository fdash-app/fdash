//! What the browsers of pages tell, and what a page is given when its browser is there.

use fdash_contracts::{FrameFile, HostToFrameInitSlot};
use fdash_json::Json;

use super::App;
use super::pages::kind_of;
use crate::image::Extent;
use crate::page::{PageHost, PageStart, RenditionFrame};
use crate::path_dto::to_dto;
use crate::place::last_name;
use crate::tab::{FileView, TabContent};

/// What happened to a page's browser.
#[derive(Debug, Clone, PartialEq)]
pub enum PageAct {
    /// The browser is there and will load the page.
    Made {
        /// Random and for this page alone, 22 to 128 letters, digits, `-` and `_`.
        token: String,
        size: Extent,
        pixel_ratio: f64,
    },
    /// The page said this, as JSON.
    Said(String),
    FocusCame,
    FocusWent,
    /// A key that the browser leaves to the app takes the focus back.
    FocusTaken,
    /// Its process ended, or it could not start.
    Failed(String),
    Retry,
}

impl App {
    pub(super) fn page_acted(&mut self, id: u64, act: PageAct) {
        let Some(page) = self.pages.live.get_mut(&id) else {
            return;
        };
        match act {
            PageAct::Made {
                token,
                size,
                pixel_ratio,
            } => {
                let frame = RenditionFrame { size, pixel_ratio };
                let frame = page.option.uses_renditions.then_some(frame);
                self.make_page(id, token, frame);
            }
            PageAct::Said(message) => {
                if let (Some(host), Ok(message)) = (&mut page.host, Json::parse(&message)) {
                    host.receive(message);
                    if page.has_started() {
                        // Also one that came late: it is there now.
                        page.deadline = None;
                        page.has_failed = false;
                    }
                    self.do_page_steps();
                }
            }
            PageAct::FocusCame => {
                let tab = page.tab.clone();
                if let Some(host) = &mut page.host {
                    host.focus_entered();
                }
                self.pages.has_focus = Some(id);
                self.pages.left = None;
                if self.dialog.is_none() {
                    self.workspace.activate(&tab);
                    self.menu = None;
                    self.path_edit = None;
                    self.are_jobs_open = false;
                }
            }
            PageAct::FocusWent => {
                self.pages.has_focus = self.pages.has_focus.filter(|page| *page != id);
            }
            PageAct::FocusTaken => {
                let tab = page.tab.clone();
                self.leave_page(tab);
            }
            PageAct::Failed(_) => {
                page.deadline = None;
                page.has_failed = true;
                if let Some(host) = &mut page.host {
                    host.close();
                }
            }
            PageAct::Retry => {
                let tab = page.tab.clone();
                self.retry_page(&tab);
            }
        }
    }

    fn make_page(&mut self, id: u64, token: String, frame: Option<RenditionFrame>) {
        let frames = self.pages.keeper.frames();
        let is_shown = frames
            .iter()
            .any(|frame| frame.id == id && frame.is_visible);
        let Some(page) = self.pages.live.get(&id) else {
            return;
        };
        let Some(tab) = self.workspace.find(&page.tab) else {
            return;
        };
        let (slot, file, files, state) = match &tab.content {
            TabContent::File { path, view, .. } => {
                let file = FrameFile {
                    path: to_dto(path),
                    display_name: last_name(path).into(),
                    size: None,
                    mime_type: None,
                };
                let state = match view {
                    FileView::Page { state, .. } => state.clone(),
                    _ => None,
                };
                (HostToFrameInitSlot::Viewer, Some(file), None, state)
            }
            TabContent::Page(page) => {
                let (files, state) = (page.files.clone(), page.state.clone());
                (HostToFrameInitSlot::Tab, None, files, state)
            }
            TabContent::Folder(_) => return,
        };
        let start = PageStart {
            plugin_id: page.option.plugin_id.clone(),
            slot,
            token,
            theme: self.pages.look.clone(),
            situation: self.situation(kind_of(Some(tab)), is_shown),
            file,
            files,
            state,
        };
        let host = PageHost::new(start, page.option.rights, frame);
        if let Some(page) = self.pages.live.get_mut(&id) {
            page.host = Some(host);
        }
    }
}
