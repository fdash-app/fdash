//! What the user did besides typing and moving a cursor, without the numbers that the session adds.

use fdash_contracts::{
    ScreenMessage, ScreenMessageCollapse, ScreenMessageDismiss, ScreenMessageOpen,
    ScreenMessagePaste, ScreenMessagePress, ScreenMessageSelect, ScreenMessageSort,
    ScreenMessageSubmit,
};
use fdash_json::WireText;

use crate::described::Id;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UserAction {
    Submit {
        id: Id,
    },
    /// A button; `action`: of a row, by the row's key and the id of the action.
    Press {
        id: Id,
        action: Option<(WireText, WireText)>,
    },
    Dismiss {
        id: Id,
    },
    /// One row, those from `row` to `to`, or all without both. `is_only`: and nothing else.
    Select {
        id: Id,
        row: Option<WireText>,
        to: Option<WireText>,
        is_selected: bool,
        is_only: bool,
    },
    Collapse {
        id: Id,
        row: WireText,
        is_collapsed: bool,
    },
    /// A row or a card.
    Open {
        id: Id,
        row: WireText,
    },
    Sort {
        id: Id,
        column: WireText,
        is_descending: bool,
    },
    Paste {
        id: Id,
        row: WireText,
        columns: Vec<WireText>,
        lines: Vec<Vec<WireText>>,
        is_for_selected: bool,
    },
}

impl UserAction {
    pub const fn id(&self) -> &Id {
        match self {
            Self::Submit { id }
            | Self::Press { id, .. }
            | Self::Dismiss { id }
            | Self::Select { id, .. }
            | Self::Collapse { id, .. }
            | Self::Open { id, .. }
            | Self::Sort { id, .. }
            | Self::Paste { id, .. } => id,
        }
    }

    /// `seen`: the drawing the user saw.
    pub fn message(self, n: u64, seen: u64) -> ScreenMessage {
        match self {
            Self::Submit { id } => ScreenMessage::Submit(ScreenMessageSubmit { n, id, seen }),
            Self::Press { id, action } => {
                let (row, action) = action.unzip();
                ScreenMessage::Press(ScreenMessagePress {
                    n,
                    id,
                    seen,
                    row,
                    action,
                })
            }
            Self::Dismiss { id } => ScreenMessage::Dismiss(ScreenMessageDismiss { n, id, seen }),
            Self::Select {
                id,
                row,
                to,
                is_selected: selected,
                is_only: only,
            } => ScreenMessage::Select(ScreenMessageSelect {
                n,
                id,
                seen,
                row,
                to,
                selected,
                only,
            }),
            Self::Collapse {
                id,
                row,
                is_collapsed: collapsed,
            } => ScreenMessage::Collapse(ScreenMessageCollapse {
                n,
                id,
                seen,
                row,
                collapsed,
            }),
            Self::Open { id, row } => ScreenMessage::Open(ScreenMessageOpen { n, id, seen, row }),
            Self::Sort {
                id,
                column,
                is_descending: descending,
            } => ScreenMessage::Sort(ScreenMessageSort {
                n,
                id,
                seen,
                column,
                descending,
            }),
            Self::Paste {
                id,
                row,
                columns,
                lines,
                is_for_selected: every_selected,
            } => ScreenMessage::Paste(ScreenMessagePaste {
                n,
                id,
                seen,
                row,
                columns,
                lines,
                every_selected,
            }),
        }
    }
}
