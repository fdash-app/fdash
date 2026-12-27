//! What a renderer shows besides the description itself: a row with what the user typed in it, the words of fdash, and the
//! buttons of a menu.

mod buttons;
mod row;
mod table;
mod words;

pub use buttons::{MenuButton, Pressable, pressable, row_menu};
pub use row::{CellView, RowView, Ticked, row_view};
pub use table::{problems_of, table_parts};
pub use words::{Say, news_text, problem_text};
