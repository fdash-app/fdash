//! The text of a file of any size: what of it is read, searched, counted and followed. Who draws it wraps and scrolls. Nothing here waits: [`TextViewer::settle`] says what to ask, and the answers come back to it.

mod bytes;
mod content;
mod encoding;
mod file;
mod find_bar;
mod follow;
mod line_bar;
mod line_search;
mod lines;
mod loaded;
mod loader;
mod marks;
mod numbers;
mod options;
mod places;
mod positions;
mod reading;
mod said;
mod scans;
mod search;
mod selection;
mod show;
mod viewer;
mod viewer_acts;
mod viewer_answers;
mod viewer_finds;

pub use bytes::{FileBytes, Missing, News, RangeAnswer, RangeAsk};
pub use content::{ContentHead, ContentRequest, CoreFailure, json_of};
pub use encoding::{TextEncoding, steps};
pub use file::{Block, TextFile};
pub use line_bar::typed_line;
pub use line_search::LineState;
pub use lines::{Edge, Piece, break_length, shown, text_of};
pub use loaded::{LoadedBlock, Show, Target};
pub use numbers::TopLine;
pub use options::{TextOption, TextOptions};
pub use places::{Spot, lines_of};
pub use positions::{position_of, target_of};
pub use reading::{ContentAnswer, Reading, whole_lines};
pub use said::{Said, SaidKey, SaidValue};
pub use scans::{
    Counts, CountsPart, FoundLine, MatchesQuestion, Query, ScanAnswer, ScanAsk, ScanProgress,
    ScanQuestion, TextMatch,
};
pub use search::{MatchCount, SearchState};
pub use viewer::{TextAsk, TextViewer};
pub use viewer_acts::{KeyDone, Panel, Scroll, TextAct, TextTool};
