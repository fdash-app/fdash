//! What comes into the app and what goes out of it.

use fdash_contracts::WsServerMessage;

use super::{PointerButton, RowPress};
use crate::chord::KeyPress;
use crate::core_call::{CoreCall, CoreFailure, CoreReply};
use crate::folder::SortKey;
use crate::image::ImageAct;
use crate::place::Place;
use crate::tab::TabId;
use crate::text::{ScanProgress, TextAct};
use crate::workspace::Side;

/// What happened, from the user, the core or the clock.
#[derive(Debug, Clone)]
pub enum Event {
    /// The core can be asked.
    Connected,
    Disconnected {
        message: String,
    },
    /// The answer to the call of that number.
    Reply {
        call: u64,
        result: Result<CoreReply, CoreFailure>,
    },
    /// How far the scan of that call is.
    Progress {
        call: u64,
        progress: ScanProgress,
    },
    /// Something the core tells on its own.
    Core(Box<WsServerMessage>),
    /// Time went on; sent when [`super::App::next_wake`] comes.
    Tick,
    /// The window has the focus again: other programs may have changed files.
    WindowFocused,
    /// A key no text field took.
    Key(KeyPress),
    /// A command by its id, from a button or a menu.
    Run(String),
    /// A command about one job, from the buttons of its tile.
    RunJob {
        command: String,
        job: String,
    },
    Row(RowPress),
    /// A column's head.
    SortBy(SortKey),
    /// A press in a panel beside its rows.
    PanelPressed(Side),
    TabPressed {
        tab: TabId,
        button: PointerButton,
    },
    TabClosed(TabId),
    NewTab(Side),
    /// A folder of the path row; `None` is the roots overview.
    CrumbPressed {
        side: Side,
        place: Place,
    },
    PathMenu(Side),
    AppMenu,
    /// The text of the field in use changed.
    TextEdited(String),
    MenuPressed(usize),
    MenuClosed,
    DialogPressed(usize),
    DialogChosen(usize),
    DialogToggled,
    DialogClosed,
    MessageDismissed,
    /// How many whole rows a list has room for.
    RowsSeen {
        side: Side,
        count: usize,
    },
    /// Something done to the text a panel shows.
    Text {
        side: Side,
        act: TextAct,
    },
    /// Something done to the image a panel shows.
    Image {
        side: Side,
        act: ImageAct,
    },
    /// The user went into the dialog's field with the mouse.
    FieldPressed,
    /// Entries dropped on a panel, or on one of its folders.
    Dropped {
        from: Side,
        to: Side,
        row: Option<usize>,
        is_move: bool,
    },
}

/// What the world outside does for the app.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Call {
        call: u64,
        key: String,
        request: CoreCall,
    },
    /// Nobody waits for the answer to that call any more.
    Cancel(u64),
    CopyText(String),
    /// Stores the session, given back at the next start.
    SaveSession(String),
}
