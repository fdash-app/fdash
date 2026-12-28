//! What the screen of a viewer has besides: the file it shows, and the way to others.
use super::error::Result;
use super::file::FilePath;
use super::open_file::OpenScreenFile;
use super::session::{SharedCell, ViewedCell, around, show, viewer_of};
use crate::types::PluginError;

/// Another file that the viewer can show, for [`Viewer::show`].
#[derive(Debug, Clone)]
pub struct Neighbour {
    pub path: FilePath,
    pub display_name: String,
}

/// The files around the one shown, in the list the user opened it from: its order, its filter, and only the files that this viewer opens.
/// The screen is drawn again when that changes. A file that is gone keeps its place in it.
#[derive(Debug, Clone, Default)]
pub struct Around {
    pub previous: Option<Neighbour>,
    pub next: Option<Neighbour>,
    pub first: Option<Neighbour>,
    pub last: Option<Neighbour>,
    /// The place of the shown file, 1 for the first.
    pub position: Option<usize>,
    pub count: Option<usize>,
}

/// The file of a viewer and its steps to others, from [`cx.viewer()`](super::Cx::viewer). A clone is the same one; keep it in the state,
/// as the view asks it.
#[derive(Clone)]
pub struct Viewer {
    shared: SharedCell,
    viewed: ViewedCell,
}

impl Viewer {
    pub(crate) fn of(shared: &SharedCell) -> Option<Self> {
        let viewed = viewer_of(shared)?;
        Some(Self {
            shared: shared.clone(),
            viewed,
        })
    }

    /// The file that is shown now: the one it was opened with, after [`show`](Self::show) the other one.
    pub fn file(&self) -> OpenScreenFile {
        OpenScreenFile::of(&self.shared, self.viewed.borrow().shown())
    }

    /// Known from the beginning when fdash has the list, which it has when the user came from it. After a reload of the page nothing is
    /// known until a moment after the first call. Of the next files 50 are known on each side.
    pub fn around(&self) -> Around {
        around(&self.shared, &self.viewed)
    }

    /// Shows another file: opens it, closes the one before and names the tab after it. What was saved was about the file before, so
    /// the States of `cx.saved_state()` begin anew then. A file that cannot be opened, as it is gone or may not be read, is shown too, with
    /// the reason as its `problem`: the user sees why, and goes on from there. A file of another folder is refused at once with the code
    /// `PermissionDenied`.
    ///
    /// A second call while one is on its way wins, and the first one fails with the code `Cancelled`, which the user is not told. So that
    /// no press is lost, `around()` is about the asked file at once, and a button whose work calls this first of all is not busy
    /// meanwhile.
    pub async fn show(&self, neighbour: &Neighbour) -> Result<OpenScreenFile, PluginError> {
        let shown = show(&self.shared, &self.viewed, neighbour).await?;
        Ok(OpenScreenFile::of(&self.shared, shown))
    }
}
