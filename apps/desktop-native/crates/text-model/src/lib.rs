//! The text of a file of any size: what of it is read, how it is laid out in rows and columns, searched, counted and
//! followed. The rules are those of the web app's text viewer (`plugins/text-viewer`); `shared/vectors.json` holds this
//! side to its answers. Nothing here waits: [`TextViewer::settle`] says what to ask, and the answers come back to it.

mod bytes;
mod encoding;
mod file;
mod find_bar;
mod follow;
mod grid;
mod layout;
mod line_bar;
mod lines;
mod loader;
mod marks;
mod numbers;
mod options;
mod places;
mod positions;
mod scans;
mod search;
mod selection;
mod show;
mod sizes;
mod viewer;
mod viewer_acts;
mod viewer_answers;
mod viewer_finds;
mod window;

pub use bytes::{FileBytes, Missing, News, RangeAnswer, RangeAsk};
pub use encoding::TextEncoding;
pub use file::{Block, TextFile};
pub use grid::{Grid, PieceMark, TextBody, TextPiece, TextRowView};
pub use layout::{Extent, Fit, Laid, Layout, PointerAct};
pub use line_bar::typed_line;
pub use lines::{Edge, Piece, text_of};
pub use options::{TextOption, TextOptions};
pub use places::{LoadedBlock, Spot, byte_of, lines_of, spot_of};
pub use positions::{position_of, target_of};
pub use scans::{
    Counts, CountsPart, FoundLine, MatchesQuestion, Query, ScanAnswer, ScanAsk, ScanFailure,
    ScanProgress, ScanQuestion, TextMatch,
};
pub use show::{BarView, NoteView, TextFrame, ToolPanelView, ToolView};
pub use sizes::{Sizes, count};
pub use viewer::{TextAsk, TextViewer};
pub use viewer_acts::{BarAct, TextAct, TextAxis, TextTool};
