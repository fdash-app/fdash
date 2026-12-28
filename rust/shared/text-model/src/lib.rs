//! The text of a file of any size, in layers that a client of the core shares (ADR-0058). `reader` reads,
//! decodes and asks the core; `view` is one look at a text: what is loaded and seen, its place, search and selection; `text` is one text with all its views;
//! `viewer` is a text as it is drawn, with its keys, following and what is said of it. A layer knows only those before it. Who draws
//! wraps and scrolls. Nothing here waits: `settle` says what to ask, and the answers come back.

mod reader;
mod text;
mod view;
mod viewer;

pub use reader::{
    Block, Charset, ContentAnswer, ContentHead, ContentRequest, CoreFailure, Counts, CountsPart,
    Edge, EncodingAsk, EncodingQuestion, FileBytes, FoundLine, MatchesQuestion, Missing, News,
    Piece, Query, RangeAnswer, RangeAsk, ReaderAsk, Reading, ScanAnswer, ScanAsk, ScanProgress,
    ScanQuestion, Scanned, TextEncoding, TextFile, TextMatch, WhyNotRead, break_length,
    is_part_utf8, json_of, mark_of, shown, steps, text_of, whole_lines,
};
pub use text::{Text, ViewKey};
pub use view::{
    Copied, LineState, LoadedBlock, MatchCount, OpenView, SearchState, Show, Spot, Target,
    TextView, TopLine, ViewFailure, lines_of,
};
pub use viewer::{
    KeyDone, Said, SaidKey, SaidValue, Scroll, TextAct, TextAsk, TextOptions, TextViewer,
};
