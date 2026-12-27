//! Described screens of plugins (ADR-0050): everything a renderer needs to draw one, without any drawing. It takes the
//! updates of the plugin and what the user does, and says what to draw and what to tell the plugin. The rules are those of
//! web-core's `screens`; the cases in `packages/contracts/screens` hold both to the same answers. It knows no heights,
//! pixels or rows on the screen; one width in rem is asked for by the pure functions of [`arrange`].

pub mod arrange;
pub mod client;
mod described;
pub mod drawn;
mod limits;
mod ordered;
mod session;
mod table;
mod typed;

pub use described::{
    DetailsPlaces, Elements, Id, RowWindow, Rows, ScreenDescription, cell_text, children_of, id_of,
    is_disabled, kind_of, label_of, value_of,
};
pub use ordered::Ordered;
pub use session::{
    Left, Notice, Notices, ScreenSession, ScreenView, TableCursor, TableView, UserAction, number_of,
};
pub use table::{
    AfterEdit, CellEditor, KeyTaken, Press, RowClick, Shown, TableAround, TableHands, TablePlace,
    TableShape, TableStep, after_edit, pasted_cells, row_click, table_step,
};
pub use typed::{
    At, CellPlace, Draft, DraftProblem, DraftValue, Drafts, TypedAt, edit_of, redone, text_problem,
    text_value,
};
