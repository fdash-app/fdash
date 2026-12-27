//! How the parts of a screen stand beside each other, and what has room in a width. Every renderer arranges a screen by
//! these functions, so it reads the same on all of them. A width comes in as one number in rem and is not kept.

mod blocks;
mod columns;
mod shortcuts;
mod width;

pub use blocks::{
    Arranged, Block, FooterParts, arranged, blocks_of, button_of_enter, card_of_digit,
    footer_parts, is_covered, is_folded, is_pressable, numbered_cards,
};
pub use columns::{ColumnAway, TableParts, TableRoom, is_fit_column, table_room};
pub use shortcuts::{Shortcut, button_of_shortcut, shortcut_of};
pub use width::{DetailsBorder, details_border, fitting, stand_beside};
