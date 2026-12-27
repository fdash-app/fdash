//! What comes into the app and what goes out of it.

use fdash_contracts::WsServerMessage;

use super::{PageAct, PointerButton, RowPress, ScreenAct};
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
    /// The left panel's part of the width.
    Split(f32),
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
    /// What the browser of a page tells, by the page's number in [`super::App::pages`].
    Page {
        page: u64,
        act: PageAct,
    },
    /// Something done in the screen a panel shows.
    Screen {
        side: Side,
        act: ScreenAct,
    },
    /// The colours and sizes of the drawing as pages get them ([`crate::page::PAGE_TOKENS`]).
    PageLook(Vec<(String, String)>),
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

impl Event {
    /// Whether the user did something; the rest comes by itself.
    pub(super) fn is_from_user(&self) -> bool {
        match self {
            Self::Page { act, .. } => {
                matches!(
                    act,
                    PageAct::FocusCame | PageAct::FocusTaken | PageAct::Retry
                )
            }
            Self::Screen { act, .. } => {
                !matches!(act, ScreenAct::RowsSeen { .. } | ScreenAct::Width(_))
            }
            Self::Connected
            | Self::Disconnected { .. }
            | Self::Reply { .. }
            | Self::Progress { .. }
            | Self::Core(_)
            | Self::Tick
            | Self::RowsSeen { .. }
            | Self::PageLook(_)
            | Self::Image {
                act: ImageAct::Sized(_),
                ..
            } => false,
            _ => true,
        }
    }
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
    /// An address of the web, for the user's browser.
    OpenLink(String),
    /// A message for a page, as JSON.
    PostToPage {
        page: u64,
        message: String,
    },
    FocusPage(u64),
    /// The focus belongs to the drawing.
    FocusApp,
    /// Stores the session, given back at the next start.
    SaveSession(String),
}
