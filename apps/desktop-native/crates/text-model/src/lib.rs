//! The text of a file of any size: what of it is read, how it is laid out in rows and columns, searched, counted and
//! followed. The rules are those of the web app's text viewer (`plugins/text-viewer`); `shared/vectors.json` holds this
//! side to its answers. Nothing here waits: [`TextViewer::settle`] says what to ask, and the answers come back to it.

mod bytes;
mod encoding;
mod file;
mod find_bar;
mod follow;
mod line_bar;
mod lines;
mod loader;
mod marks;
mod measure;
mod numbers;
mod options;
mod places;
mod positions;
mod scans;
mod search;
mod selection;
mod show;
mod shown_rows;
mod sizes;
mod viewer;
mod viewer_acts;
mod viewer_answers;
mod viewer_finds;
mod window;
mod wrap;

pub use bytes::{FileBytes, Missing, News, RangeAnswer, RangeAsk};
pub use encoding::TextEncoding;
pub use file::{Block, TextFile};
pub use line_bar::typed_line;
pub use lines::{Edge, Piece, text_of};
pub use measure::{Grid, Measure};
pub use options::{TextOption, TextOptions};
pub use places::{LoadedBlock, Spot};
pub use positions::{position_of, target_of};
pub use scans::{
    Counts, CountsPart, FoundLine, MatchesQuestion, Query, ScanAnswer, ScanAsk, ScanFailure,
    ScanProgress, ScanQuestion, TextMatch,
};
pub use show::{
    BarView, NoteView, PieceMark, TextBody, TextPiece, TextRowView, ToolPanelView, ToolView,
};
pub use sizes::{Sizes, count};
pub use viewer::{TextAsk, TextViewer};
pub use viewer_acts::{BarAct, TextAct, TextAxis, TextTool};
