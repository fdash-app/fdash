//! What a plugin described: its elements and rows, kept in line by updates.

mod description;
mod element;
mod places;
mod structure;

pub use description::{Elements, RowWindow, Rows, ScreenDescription, follows, kept};
pub use element::{
    Id, cell_text, children_of, count, id_of, is_disabled, is_refused, is_same_field, kind_of,
    label_of, value_of,
};
pub use places::DetailsPlaces;
pub use structure::structure_problem;
