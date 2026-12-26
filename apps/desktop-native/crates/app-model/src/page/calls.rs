//! What a page host asks of the app and the core, and what it gets back.

use fdash_contracts::{
    ErrorBody, ErrorCode, FormValuesDto, FrameJob, FrameShowMessageParamsLevel, VfsPathDto,
};
use fdash_json::{Json, WireText};

/// Tells the asks of one host apart.
pub type AskId = u64;

/// What the app says to a call: the result as the protocol has it, or why not.
pub type PageAnswer = Result<Json, ErrorBody>;

/// A call that the rules let pass.
#[derive(Debug, Clone, PartialEq)]
pub enum PageCall {
    ListDirectory {
        path: VfsPathDto,
        cursor: Option<WireText>,
    },
    Stat(VfsPathDto),
    FileUrl(VfsPathDto),
    TextUrl(VfsPathDto),
    /// The rendition for an image `edge` device pixels long; with facts the core finds out the placeholder and the size
    /// of the source first.
    Rendition {
        path: VfsPathDto,
        edge: u64,
        with_facts: bool,
    },
    /// The plugin's settings that hold on this device.
    Settings,
    SaveSettings(FormValuesDto),
    /// Where the user is in a viewer's file, or in a page with a tab of its own (no path).
    SaveState {
        path: Option<VfsPathDto>,
        state: Json,
    },
    StartTask {
        task_id: WireText,
        input: Json,
        title: Option<WireText>,
    },
    CancelTask(String),
    InvokeCommand(WireText),
    OpenPath(VfsPathDto),
    ShowMessage {
        level: FrameShowMessageParamsLevel,
        text: WireText,
    },
    /// The viewer shows another file of its folder now.
    Showing(VfsPathDto),
    Data(DataCall),
    /// The host itself asks how a job is; [`super::PageHost::job_found`] takes the answer.
    FindJob(String),
}

/// What the page's plugin keeps for the user.
#[derive(Debug, Clone, PartialEq)]
pub enum DataCall {
    Get(WireText),
    Set(WireText, Json),
    Delete(WireText),
    List(Option<WireText>),
}

/// What the core says of one job.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::large_enum_variant,
    reason = "made once per question and used up at once"
)]
pub enum FoundJob {
    Job(FrameJob),
    /// The core has no such job.
    Gone,
    /// The core was not reached.
    Unknown,
}

pub fn failure(code: ErrorCode, message: impl Into<WireText>) -> ErrorBody {
    ErrorBody {
        code,
        message: message.into(),
        details: None,
    }
}
