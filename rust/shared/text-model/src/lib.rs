//! The text of a file of any size, in three layers that a client of the core shares (ADR-0058). `reader` reads,
//! decodes and asks the core; `view` is one look at a text: what is loaded and seen, its place, search and selection;
//! `viewer` is today's viewer with its panels, keys, following and words. A layer knows only those before it. Who draws
//! wraps and scrolls. Nothing here waits: `settle` says what to ask, and the answers come back.

mod reader;
mod view;
mod viewer;

pub use reader::{
    Block, ContentAnswer, ContentHead, ContentRequest, CoreFailure, Counts, CountsPart, Edge,
    FileBytes, FoundLine, MatchesQuestion, Missing, News, Piece, Query, RangeAnswer, RangeAsk,
    ReaderAsk, Reading, ScanAnswer, ScanAsk, ScanProgress, ScanQuestion, Scanned, TextEncoding,
    TextFile, TextMatch, TextReader, break_length, json_of, shown, steps, text_of, whole_lines,
};
pub use view::{
    Copied, LineState, LoadedBlock, MatchCount, SearchState, Show, Spot, Target, TextView, TopLine,
    ViewFailure, lines_of, position_of, target_of,
};
pub use viewer::{
    KeyDone, Panel, Said, SaidKey, SaidValue, Scroll, TextAct, TextAsk, TextOption, TextOptions,
    TextTool, TextViewer, typed_line,
};
