//! What a drawing shows: plain values with the final texts, nothing left to decide but how it looks. Rows are asked for
//! by the range on screen, so a folder of any size costs the same.

mod controls;
mod pages;
mod rows;
mod screens;
mod tabs;

use std::ops::Range;

use crate::app::MessageTone;
use crate::folder::SortKey;
use crate::image::ImageBody;
use crate::listing::RowKind;
use crate::place::Place;
use crate::tab::TabId;
use crate::text::TextBody;
use crate::titles::TabTitle;
use crate::workspace::Side;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabView {
    pub id: TabId,
    pub title: TabTitle,
    /// Stands for the name of the roots overview, or shows that it is a file.
    pub icon: Option<&'static str>,
    pub is_active: bool,
    /// Active in the panel with the focus.
    pub is_current: bool,
    pub is_locked: bool,
    /// The accessible name of its X.
    pub close_label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crumb {
    pub text: String,
    pub place: Place,
    /// Below the folder shown: where the tab was before.
    pub is_ahead: bool,
    pub is_current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathView {
    Crumbs(Vec<Crumb>),
    /// The path being typed.
    Edited {
        label: String,
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnView {
    pub key: SortKey,
    pub text: String,
    /// The direction when the list is sorted by it.
    pub descending: Option<bool>,
}

/// The middle of a panel.
#[derive(Debug, Clone, PartialEq)]
pub enum BodyView {
    List {
        rows: usize,
        cursor: Option<usize>,
        /// Another number than before: bring the cursor into view.
        reveal: u64,
    },
    /// The text of a file, as much of it as is seen.
    Text(Box<TextBody>),
    Image(Box<ImageBody>),
    /// A page of a plugin, drawn by a browser over this place ([`PageView`]).
    Page {
        page: u64,
        /// Why there is none, with the text of the button that loads it again.
        problem: Option<(String, String)>,
    },
    /// A screen that a plugin describes ([`crate::App::screen`]).
    Screen(ScreenPhase),
    /// Words instead of rows.
    Notice {
        text: String,
        detail: Option<String>,
    },
}

/// Whether a described screen can be worked in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScreenPhase {
    Open,
    /// The last drawing is shown, when there is one.
    Opening(String),
    Ended {
        text: String,
        detail: String,
        retry: String,
    },
}

/// A page of a plugin that is loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageView {
    /// Another one for every page, also when one is loaded again.
    pub id: u64,
    /// The panel that shows it; `None` for one behind another tab.
    pub side: Option<Side>,
    /// The whole address, with the look in it.
    pub address: String,
    /// Its accessible name.
    pub label: String,
    pub has_failed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowView {
    pub text: String,
    /// Beside the name, muted.
    pub secondary: Option<String>,
    pub icon: &'static str,
    pub kind: RowKind,
    pub extension: String,
    pub size: String,
    pub date: String,
    pub is_marked: bool,
    pub is_hidden: bool,
    pub is_cursor: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusView {
    pub text: String,
    /// What is typed to filter the list.
    pub filter: Option<String>,
}

/// A command as a button or a menu row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionView {
    pub command: String,
    pub text: String,
    pub icon: String,
    /// The key that does the same.
    pub hint: Option<String>,
    pub is_enabled: bool,
    pub is_checked: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuView {
    pub title: String,
    pub items: Vec<ActionView>,
    pub focused: Option<usize>,
}

/// The text field in use, in a dialog or in place of a path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditedText {
    /// Tells one use of the field from the next.
    pub key: String,
    pub label: String,
    pub text: String,
    /// What is selected when the field comes up, in bytes: the part most likely typed over.
    pub selected: Range<usize>,
    pub is_focused: bool,
    /// Enter begins another line.
    pub is_multiline: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageView {
    pub text: String,
    pub tone: MessageTone,
    pub dismiss_label: String,
}
