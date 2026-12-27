//! The app without a screen: what it knows, what a user's action changes, and what a drawing shows. No framework,
//! no files, no clock: [`App::handle`] takes in an [`Event`] and says with [`Effect`]s what the world outside shall do;
//! the functions of [`view`] say what to draw.

mod app;
mod catalogue;
mod chord;
mod core_call;
mod dialog;
mod folder;
mod folder_view;
mod format;
pub mod image;
mod jobs;
mod keymap;
mod listing;
pub mod page;
mod panel;
pub mod path_dto;
mod path_input;
mod place;
mod rows;
mod screen_tab;
mod sides;
mod tab;
mod texts;
mod titles;
pub mod view;
mod workspace;

pub use app::{
    App, Effect, Event, HALF, Message, MessageTone, OpenMenu, PageAct, PointerButton, RowPress,
    ScreenAct, Setup, ThemeChoice,
};
pub use catalogue::{Catalogue, Command, MenuKind};
pub use chord::{KeyPress, canonical_chord};
pub use core_call::{
    ContentHead, CoreCall, CoreFailure, CoreReply, CoreRequest, Exchange, JobChange, PluginAsk,
    ScreenAsk,
};
pub use dialog::{Button, Check, Choice, Dialog, DialogPart, Field, Purpose, Tone};
/// The shared logic of the screens that plugins describe.
pub use fdash_screen_model as screen;
pub use folder::{FolderTab, HISTORY_LIMIT, MarkMode, RowName, Sort, SortKey, ViewOptions};
/// The shared logic of texts, and how this app draws them.
pub mod text {
    pub use fdash_text_grid::{
        BarAct, BarView, GridAct as TextAct, GridViewer as TextViewer, PieceMark, PointerAct,
        TextAxis, TextBody, TextPiece, TextRowView,
    };
    pub use fdash_text_model::*;
}
pub use fdash_text_model::count;
pub use format::{DateStyle, Formats};
pub use jobs::{JOB_LINGER_MS, JobKind, JobTile, Jobs, LabelForm, job_label, job_tile};
pub use keymap::{KeyAction, KeyFocus, Keymap};
pub use listing::{Entry, NameOrder, RowKind};
pub use panel::{MAX_TABS_PER_PANEL, Panel};
pub use path_input::{NotAPlace, typed_place};
pub use place::{Place, is_within, parent_of, place_text, root_name, trail_after, trail_places};
pub use rows::{MarkedTotal, Rows};
pub use screen_tab::{LiveScreen, Spot, TableHold};
pub use sides::Sides;
pub use tab::{FileView, OwnPage, Tab, TabContent, TabId};
pub use texts::Texts;
pub use titles::{TabTitle, tab_titles};
pub use workspace::{Side, Workspace};
