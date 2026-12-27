//! What the app asks the core, and how each question and its answer travel. A link only carries them: it sends the
//! request of an [`Exchange`] and hands it each answer until it is done, away from the drawing thread.

mod exchange;
mod image_calls;
mod listing_parts;
mod page_calls;
mod text_calls;

use std::sync::Arc;

use fdash_contracts::{
    ApiError, ConflictPolicyDto, FormValuesDto, JobDto, Json, ListingTag, PlanDto,
    PluginCommandResultDto, PluginDto, PluginSettingsResponseDto, Record, RouteName, ScreenMessage,
    ScreenOpening, TransferPlanRequestKind, UserSettingsDto, WireText,
};
use fdash_domain::{EntryName, VfsPath};

use crate::image::{OfferState, PictureBytes, SizeLevel};
use crate::listing::Entry;
use crate::page::PageAsk;
use crate::text::{RangeAnswer, ScanAnswer, ScanAsk, TextOption, TextOptions};

pub use exchange::Exchange;

#[derive(Debug, Clone, PartialEq)]
pub enum CoreCall {
    Settings,
    Jobs,
    Roots,
    /// A folder; with the tag of a listing the app has, it comes only when something changed since.
    List {
        path: VfsPath,
        known: Option<ListingTag>,
    },
    /// The bytes of a file from `from` up to but not including `to`.
    Range {
        path: VfsPath,
        from: u64,
        to: u64,
    },
    /// A token for the scans of a text.
    TextToken(VfsPath),
    /// A question about a whole text, which may take long.
    Scan(ScanAsk),
    TextOptions,
    SaveTextOption {
        revision: u64,
        option: TextOption,
        is_on: bool,
    },
    /// What rendition of an image there is for a longest edge; `with_facts` finds out its size, whatever it takes.
    ImageOffer {
        path: VfsPath,
        edge: u64,
        with_facts: bool,
    },
    /// The rendition a token stands for.
    ImagePicture {
        token: String,
    },
    /// The setting "Image size".
    ImageLevel,
    Transfer {
        kind: TransferPlanRequestKind,
        sources: Vec<VfsPath>,
        target: VfsPath,
        policy: ConflictPolicyDto,
    },
    CreateFolder {
        parent: VfsPath,
        name: EntryName,
    },
    Rename {
        path: VfsPath,
        name: EntryName,
    },
    Delete(Vec<VfsPath>),
    /// Starts the job of a plan the core made.
    Submit {
        plan: String,
    },
    ChangeJob {
        job: String,
        change: JobChange,
    },
    /// The answer to a job's question, as the contract writes it.
    AnswerJob {
        job: String,
        answer: Json,
    },
    /// About plugins, their pages and what they propose.
    Plugins(PluginAsk),
}

#[derive(Debug, Clone, PartialEq)]
pub enum PluginAsk {
    /// All plugins with what they offer.
    List,
    /// What a page of the plugin asks.
    OfPage {
        plugin: String,
        ask: PageAsk,
    },
    /// A session of a described screen.
    OfScreen {
        plugin: String,
        screen: String,
        session: String,
        ask: ScreenAsk,
    },
    Settings(String),
    SaveSettings {
        plugin: String,
        revision: u64,
        values: FormValuesDto,
    },
    RunCommand {
        plugin: String,
        command: String,
        selection: Vec<VfsPath>,
        /// The folder that is listed, if one is.
        folder: Option<VfsPath>,
    },
    CancelForm {
        plugin: String,
        form: String,
    },
    /// A plan that a task left, to look at.
    Plan(String),
    DiscardPlan(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ScreenAsk {
    Open(ScreenOpening),
    Send(Vec<ScreenMessage>),
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobChange {
    Cancel,
    Remove,
    Resume,
    Retry,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CoreReply {
    Settings(Box<UserSettingsDto>),
    Jobs(Vec<JobDto>),
    /// A folder, or the roots, which have no tag.
    Entries {
        entries: Arc<[Entry]>,
        tag: Option<ListingTag>,
    },
    /// The folder is as the known tag says.
    SameEntries,
    Range(RangeAnswer),
    /// How many seconds it lives.
    TextToken {
        token: String,
        seconds: u64,
    },
    Scan(ScanAnswer),
    TextOptions {
        revision: u64,
        options: TextOptions,
    },
    ImageOffer(OfferState),
    ImagePicture(PictureBytes),
    ImageLevel(SizeLevel),
    Plan(String),
    Job(Box<JobDto>),
    Plugins(Vec<PluginDto>),
    /// The answer to a page as it gets it.
    OfPage(Json),
    PluginSettings(Box<PluginSettingsResponseDto>),
    Outcome(Box<PluginCommandResultDto>),
    PlanToReview(Box<PlanDto>),
    Done,
}

/// Why the core did not do what it was asked.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CoreFailure {
    /// The code of the contract, such as `NOT_FOUND`; empty when no answer came.
    pub code: String,
    pub message: String,
    /// `details.reason` of the contract, where a code has several.
    pub reason: String,
}

impl CoreFailure {
    pub fn of(error: &ApiError) -> Self {
        let details = error.error.details.as_ref();
        let reason = details.and_then(|details| details.get("reason")?.as_text());
        Self {
            code: error.error.code.as_str().to_owned(),
            message: error.error.message.to_string_lossy().into_owned(),
            reason: reason
                .map(|reason| reason.to_string_lossy().into_owned())
                .unwrap_or_default(),
        }
    }

    fn protocol(message: impl Into<String>) -> Self {
        Self {
            code: "PROTOCOL_ERROR".to_owned(),
            message: message.into(),
            reason: String::new(),
        }
    }
}

/// What cannot be read of an answer.
impl From<String> for CoreFailure {
    fn from(message: String) -> Self {
        Self::protocol(message)
    }
}

/// How a request travels.
#[derive(Debug, Clone, PartialEq)]
pub enum CoreRequest {
    /// A JSON route of the API by its name.
    Route {
        route: RouteName,
        params: Option<Record<WireText>>,
        query: Option<Record<WireText>>,
        body: Option<Json>,
        /// The revision a change is based on.
        base_revision: Option<u64>,
        idempotency_key: Option<String>,
    },
    /// Content that comes as a stream, by its place below the API.
    Content {
        path: &'static str,
        query: Vec<(&'static str, String)>,
        /// Up to but not including the second byte.
        range: Option<(u64, u64)>,
    },
}

/// The beginning of the answer to a [`CoreRequest::Content`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ContentHead {
    pub status: u16,
    pub headers: Vec<(String, String)>,
}

impl ContentHead {
    pub fn header(&self, name: &str) -> Option<&str> {
        let mut headers = self.headers.iter();
        let found = headers.find(|(known, _)| known.eq_ignore_ascii_case(name));
        found.map(|(_, value)| value.as_str())
    }
}
