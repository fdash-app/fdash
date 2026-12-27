//! The images in tabs: what they ask goes to the core, what comes back to them, and the list they were opened from
//! follows them.

use fdash_domain::VfsPath;

use super::App;
use super::replies::Waiting;
use crate::core_call::{CoreCall, CoreFailure, CoreReply};
use crate::folder::RowName;
use crate::folder_view::{FolderView, Listing};
use crate::image::{ImageAct, ImageAsk, ImageViewer, Trouble};
use crate::jobs::error_text;
use crate::rows::Rows;
use crate::tab::{FileView, Tab, TabContent, TabId};
use crate::workspace::Side;

/// What an image asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ImageQuestion {
    Folder,
    Offer(u64),
    Picture(u64),
}

impl App {
    /// The image the panel shows.
    pub(crate) fn image_of(&self, side: Side) -> Option<&ImageViewer> {
        self.images_shown
            .get(&self.workspace.panel(side).active().id)
    }

    pub(super) fn image_mut(&mut self, side: Side) -> Option<&mut ImageViewer> {
        self.images_shown
            .get_mut(&self.workspace.panel(side).active().id)
    }

    /// Opens the images of shown tabs, and lets go of the others: they open again where they were.
    pub(super) fn settle_images(&mut self) {
        let shown = Side::BOTH.map(|side| self.workspace.panel(side).active().id.clone());
        self.images_shown.retain(|id, _| shown.contains(id));
        self.cancel_calls(
            |waiting| matches!(waiting, Waiting::Image(tab, _) if !shown.contains(tab)),
        );
        if !self.is_connected {
            return;
        }
        for side in Side::BOTH {
            let tab = self.workspace.panel(side).active();
            let TabContent::File {
                path,
                view: FileView::Image { scale },
                ..
            } = &tab.content
            else {
                continue;
            };
            let (id, path, scale) = (tab.id.clone(), path.clone(), *scale);
            let level = self.image_level;
            let image = self.images_shown.entry(id.clone());
            let image = image.or_insert_with(|| ImageViewer::new(&path, scale, level));
            image.set_level(level);
            let list = tab.opener().and_then(|opener| self.folders.get(opener));
            let has_folder =
                |view: &&FolderView| view.place == path.parent() && view.listing == Listing::Ready;
            if let Some(list) = list.filter(has_folder) {
                image.follow(list.rows());
            }
            let asks = image.settle();
            let now = image.path();
            let scale = image.kept_scale().unwrap_or(scale);
            if now != path {
                self.follow_file(&id, &now);
            }
            let view = FileView::Image { scale };
            self.workspace.keep_view(&id, now, view);
            for ask in asks {
                self.ask_for_image(&id, ask);
            }
        }
    }

    /// Puts the cursor of the list a file was opened from on the file its viewer shows now, when the list has it.
    pub(super) fn follow_file(&mut self, id: &TabId, now: &VfsPath) {
        let opener = self.workspace.find(id).and_then(Tab::opener).cloned();
        let (Some(opener), Some(name)) = (opener, now.name()) else {
            return;
        };
        let name = RowName::Entry(name.clone());
        let is_listed = self.folders.get(&opener).is_some_and(|view| {
            view.place == now.parent() && view.rows().position(&name).is_some()
        });
        let Some(folder) = self.workspace.folder_of(&opener).filter(|_| is_listed) else {
            return;
        };
        folder.cursor = Some(name);
        for side in Side::BOTH {
            if self.workspace.panel(side).active().id == opener {
                self.reveal(side);
            }
        }
    }

    fn ask_for_image(&mut self, id: &TabId, ask: ImageAsk) {
        let (request, question) = match ask {
            ImageAsk::Folder(folder) => (
                CoreCall::List {
                    path: folder,
                    known: None,
                },
                ImageQuestion::Folder,
            ),
            ImageAsk::Offer {
                ask,
                path,
                edge,
                with_facts,
            } => {
                let request = CoreCall::ImageOffer {
                    path,
                    edge,
                    with_facts,
                };
                (request, ImageQuestion::Offer(ask))
            }
            ImageAsk::Picture { ask, token } => (
                CoreCall::ImagePicture { token },
                ImageQuestion::Picture(ask),
            ),
            ImageAsk::Cancel(ask) => {
                return self.cancel_calls(|waiting| {
                    matches!(waiting, Waiting::Image(tab, ImageQuestion::Offer(asked) | ImageQuestion::Picture(asked)) if tab == id && *asked == ask)
                });
            }
        };
        self.call(request, Waiting::Image(id.clone(), question));
    }

    pub(super) fn image_answered(
        &mut self,
        id: &TabId,
        question: ImageQuestion,
        call: u64,
        result: Result<CoreReply, CoreFailure>,
    ) {
        let texts = &self.texts;
        let trouble = |failure: CoreFailure| match failure.code.as_str() {
            // The token is too old, or the file changed since it was given.
            "PERMISSION_DENIED" | "NOT_FOUND" => Trouble::Token,
            "UNSUPPORTED" => Trouble::Damaged,
            _ => Trouble::NotRead(error_text(&failure.code, &failure.message, texts)),
        };
        let Some(image) = self.images_shown.get_mut(id) else {
            return;
        };
        match (question, result) {
            (ImageQuestion::Folder, Ok(CoreReply::Entries { entries, .. })) => {
                // As a new tab would show it.
                image.listed(&Rows::new(entries, self.defaults, true, &self.names));
            }
            (ImageQuestion::Offer(ask), Ok(CoreReply::ImageOffer(offer))) => {
                image.offered(ask, Ok(offer));
            }
            (ImageQuestion::Offer(ask), Err(failure)) => image.offered(ask, Err(trouble(failure))),
            (ImageQuestion::Picture(ask), Ok(CoreReply::ImagePicture(bytes))) => {
                image.read(ask, call, Ok(bytes));
            }
            (ImageQuestion::Picture(ask), Err(failure)) => {
                image.read(ask, call, Err(trouble(failure)));
            }
            // Without the folder the image is shown alone.
            _ => {}
        }
    }

    pub(super) fn act_on_image(&mut self, side: Side, act: ImageAct) {
        if matches!(
            act,
            ImageAct::Pressed | ImageAct::DoubleClicked | ImageAct::Tool(_)
        ) {
            self.focus(side);
            self.path_edit = None;
        }
        if let Some(image) = self.image_mut(side) {
            image.act(act);
        }
    }

    pub(super) fn ask_image_level(&mut self) {
        self.call(CoreCall::ImageLevel, Waiting::ImageLevel);
    }
}
