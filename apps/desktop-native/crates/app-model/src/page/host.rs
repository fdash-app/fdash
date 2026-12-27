//! The host of one page: what it says is checked, what it asks is let through or refused, and what it hears is counted.

mod answers;

use std::collections::HashMap;

use fdash_contracts::{
    Contract as _, FRAME_CALL_CAPABILITIES, FormValuesDto, FrameFile, FrameJob, FrameToHost,
    FrameToHostKey, FrameToHostRpcCallMethod as Method, HostToFrame, HostToFrameContextChanged,
    HostToFrameFilesDropped, HostToFrameFilesDroppedFilesItem, HostToFrameInit,
    HostToFrameInitFilesItem, HostToFrameInitSlot, HostToFrameJobChanged, HostToFrameTheme,
    Wire as _,
};
use fdash_json::Json;

use super::ahead::Ahead;
use super::calls::{AskId, FoundJob, PageAsk, PageCall};
use super::look::theme_of;
use super::news::{JobNews, PageJobs};
use super::rules::NOT_OFFERED;
use crate::chord::KeyPress;
use crate::image::Extent;

/// The messages that carry the channel's token.
const WITH_TOKEN: [&str; 3] = ["rpc.call", "key", "focus.leave"];
/// The kind of device: whose settings hold.
const DEVICE: &str = "computer";

/// Where the page is now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageSituation {
    pub locale: String,
    /// The chords the app keeps for itself; the page hands them back.
    pub app_keys: Vec<String>,
    /// On the screen, not behind another tab.
    pub is_shown: bool,
}

/// What a page is told when it starts.
#[derive(Debug, Clone, PartialEq)]
pub struct PageStart {
    pub plugin_id: String,
    pub slot: HostToFrameInitSlot,
    /// Random, for this page alone: every later message of the page carries it.
    pub token: String,
    pub theme: Vec<(String, String)>,
    pub situation: PageSituation,
    /// What a viewer shows.
    pub file: Option<FrameFile>,
    /// What was marked when a page of its own was opened.
    pub files: Option<Vec<HostToFrameInitFilesItem>>,
    /// Where the user was before.
    pub state: Option<Json>,
}

/// What the page's plugin may do, by its manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PageRights {
    pub reads_files: bool,
    pub uses_settings: bool,
    pub runs_tasks: bool,
}

/// The size of the page, for a rendition asked for while it loads.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenditionFrame {
    pub size: Extent,
    pub pixel_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::large_enum_variant,
    reason = "a handful at a time, used up at once"
)]
pub enum PageStep {
    Post(HostToFrame),
    /// To be done; [`PageHost::answered`] (for a job [`PageHost::job_found`]) takes the answer.
    Ask {
        ask: AskId,
        call: PageCall,
    },
    /// The page handed back one of the app's keys.
    Key(String),
    /// The page gives the focus back.
    FocusLeaves,
}

/// Whose answer an ask brings.
#[derive(Debug)]
enum Purpose {
    Call {
        id: u64,
        method: Method,
    },
    FileUrlAhead,
    RenditionAhead,
    /// The smaller rendition that suits, and the first answer.
    SmallerAhead(Json),
    SettingsAhead,
    /// The settings for the change of the context with this number.
    Context(u64),
    Job {
        last: Box<FrameJob>,
        list: u64,
    },
}

/// A page and one `ready`: nothing else is taken before it, and a second one means that the browser shows another
/// document now, so the host closes and answers nothing more. The token binds the channel to the first document.
#[derive(Debug)]
pub struct PageHost {
    start: PageStart,
    rights: PageRights,
    frame: Option<RenditionFrame>,
    has_started: bool,
    is_closed: bool,
    steps: Vec<PageStep>,
    next_ask: AskId,
    asks: HashMap<AskId, Purpose>,
    file_url: Ahead<u64>,
    /// The waiting call and the edge it asked for.
    rendition: Ahead<(u64, u64)>,
    settings: Ahead<u64>,
    jobs: PageJobs,
    /// Dropped before the page said it is ready.
    dropped: Vec<HostToFrameFilesDroppedFilesItem>,
    /// Counts the changes of the context: only the newest is told.
    change: u64,
    told_situation: Option<PageSituation>,
    told_settings: Option<Json>,
}

impl PageHost {
    pub fn new(start: PageStart, rights: PageRights, frame: Option<RenditionFrame>) -> Self {
        let mut host = Self {
            start,
            rights,
            frame,
            has_started: false,
            is_closed: false,
            steps: Vec::new(),
            next_ask: 1,
            asks: HashMap::new(),
            file_url: Ahead::Used,
            rendition: Ahead::Used,
            settings: Ahead::Used,
            jobs: PageJobs::default(),
            dropped: Vec::new(),
            change: 0,
            told_situation: None,
            told_settings: None,
        };
        host.ask_ahead();
        host
    }

    /// What is to be done since this was asked last.
    pub fn take_steps(&mut self) -> Vec<PageStep> {
        std::mem::take(&mut self.steps)
    }

    /// The page said `ready` and was told where it is.
    pub fn has_started(&self) -> bool {
        self.has_started
    }

    pub fn is_closed(&self) -> bool {
        self.is_closed
    }

    pub fn start(&self) -> &PageStart {
        &self.start
    }

    /// The page is gone or is another one now: it hears nothing more.
    pub fn close(&mut self) {
        self.is_closed = true;
        self.asks.clear();
    }

    /// A message of the page; what is no valid one is left out.
    pub fn receive(&mut self, message: Json) {
        if self.is_closed {
            return;
        }
        if self.has_started && self.is_foreign(&message) {
            self.close();
            return;
        }
        let Ok(message) = FrameToHost::parse(message) else {
            return;
        };
        if !self.has_started && message != FrameToHost::Ready {
            return;
        }
        match message {
            FrameToHost::Ready if self.has_started => self.close(),
            FrameToHost::Ready => self.ready(),
            FrameToHost::RpcCall(call) => self.call(call.id, call.method, call.params),
            FrameToHost::Key(key) => self.key(&key),
            FrameToHost::FocusLeave(_) => self.steps.push(PageStep::FocusLeaves),
        }
    }

    /// A message that lacks this page's token: another document sent it.
    fn is_foreign(&self, message: &Json) -> bool {
        let text = |name: &str| message.as_object()?.get(name)?.as_text();
        text("type").is_some_and(|kind| WITH_TOKEN.iter().any(|with| *kind == **with))
            && text("token").is_none_or(|token| *token != *self.start.token)
    }

    fn ready(&mut self) {
        self.has_started = true;
        let is_offered = |call: &str| NOT_OFFERED.iter().all(|method| method.as_str() != call);
        let capabilities = FRAME_CALL_CAPABILITIES
            .iter()
            .filter_map(|(call, name)| is_offered(call).then_some(*name));
        let mut once: Vec<&str> = Vec::new();
        for capability in capabilities {
            if !once.contains(&capability) {
                once.push(capability);
            }
        }
        let (file_url, rendition) = self.settled();
        let PageSituation {
            locale,
            app_keys,
            is_shown,
        } = self.start.situation.clone();
        self.told_situation = Some(self.start.situation.clone());
        self.post(HostToFrame::Init(HostToFrameInit {
            token: self.start.token.as_str().into(),
            plugin_id: self.start.plugin_id.as_str().into(),
            slot: self.start.slot,
            theme: theme_of(&self.start.theme),
            locale: locale.into(),
            app_keys: app_keys.into_iter().map(Into::into).collect(),
            file: self.start.file.clone(),
            files: self.start.files.clone(),
            state: self.start.state.clone(),
            detached: false,
            file_url,
            rendition,
            capabilities: Some(once.into_iter().map(Into::into).collect()),
            device: Some(DEVICE.into()),
            shown: Some(is_shown),
        }));
        let dropped = std::mem::take(&mut self.dropped);
        self.files_dropped(dropped);
        let news = self.jobs.start();
        self.tell_jobs(news);
    }

    fn key(&mut self, key: &FrameToHostKey) {
        let press = KeyPress {
            code: key.code.to_string_lossy().into_owned(),
            key: String::new(),
            ctrl: key.ctrl,
            alt: key.alt,
            shift: key.shift,
            meta: key.meta,
        };
        let chord = press.chord();
        if let Some(chord) = chord.filter(|chord| self.start.situation.app_keys.contains(chord)) {
            self.steps.push(PageStep::Key(chord));
        }
    }

    /// The app's look changed.
    pub fn theme(&mut self, theme: Vec<(String, String)>) {
        self.start.theme = theme;
        let theme = theme_of(&self.start.theme);
        self.post_started(HostToFrame::Theme(HostToFrameTheme { theme }));
    }

    /// Where the page is or its plugin's settings changed: it is told all of it as it is now, unless it knows it. A page
    /// that did not start yet hears of it then and asks for the settings itself.
    pub fn context_changed(&mut self, situation: PageSituation, settings: Option<FormValuesDto>) {
        self.start.situation = situation;
        let settings = settings.map(|values| values.to_json());
        if !self.has_started {
            self.settings = settings.map_or(Ahead::Used, |values| Ahead::Came(Ok(values)));
            return;
        }
        if self.is_closed {
            return;
        }
        self.change += 1;
        if self.rights.uses_settings && settings.is_none() {
            self.ask(Purpose::Context(self.change), PageCall::Settings);
        } else {
            self.tell_context(settings.filter(|_| self.rights.uses_settings));
        }
    }

    fn tell_context(&mut self, settings: Option<Json>) {
        let situation = self.start.situation.clone();
        let is_known = self.told_situation.as_ref() == Some(&situation)
            && as_text(self.told_settings.as_ref()) == as_text(settings.as_ref());
        self.told_situation = Some(situation.clone());
        self.told_settings.clone_from(&settings);
        if is_known {
            return;
        }
        self.post(HostToFrame::ContextChanged(HostToFrameContextChanged {
            locale: situation.locale.into(),
            app_keys: situation.app_keys.into_iter().map(Into::into).collect(),
            settings: settings.and_then(|values| FormValuesDto::read(values).ok()),
            device: Some(DEVICE.into()),
            shown: Some(situation.is_shown),
        }));
    }

    /// The jobs of the page's plugin as they are now ([`super::page_jobs`]).
    pub fn jobs_changed(&mut self, jobs: Vec<FrameJob>) {
        let news = self.jobs.changed(jobs);
        self.tell_jobs(news);
    }

    pub fn job_found(&mut self, ask: AskId, found: FoundJob) {
        if let Some(Purpose::Job { last, list }) = self.asks.remove(&ask) {
            let news = self.jobs.found(*last, list, found);
            self.tell_jobs(news);
        }
    }

    fn tell_jobs(&mut self, news: Vec<JobNews>) {
        if self.is_closed {
            return;
        }
        for one in news {
            match one {
                JobNews::Tell(job) => {
                    self.post(HostToFrame::JobChanged(HostToFrameJobChanged { job }));
                }
                JobNews::Ask { last, list } => {
                    let call = PageAsk::FindJob(last.job_id.clone());
                    let last = Box::new(last);
                    self.ask(Purpose::Job { last, list }, call);
                }
            }
        }
    }

    /// Files and folders were dropped on the page.
    pub fn files_dropped(&mut self, files: Vec<HostToFrameFilesDroppedFilesItem>) {
        if !self.has_started {
            self.dropped.extend(files);
        } else if !files.is_empty() {
            let message = HostToFrame::FilesDropped(HostToFrameFilesDropped { files });
            self.post_started(message);
        }
    }

    /// The page has the focus now.
    pub fn focus_entered(&mut self) {
        self.post_started(HostToFrame::FocusEnter);
    }

    fn post_started(&mut self, message: HostToFrame) {
        if self.has_started && !self.is_closed {
            self.post(message);
        }
    }

    fn post(&mut self, message: HostToFrame) {
        self.steps.push(PageStep::Post(message));
    }

    fn ask(&mut self, purpose: Purpose, call: impl Into<PageCall>) {
        let call = call.into();
        let ask = self.next_ask;
        self.next_ask += 1;
        self.asks.insert(ask, purpose);
        self.steps.push(PageStep::Ask { ask, call });
    }
}

fn as_text(value: Option<&Json>) -> Option<String> {
    value.map(Json::to_text)
}
