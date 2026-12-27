//! The described screens in tabs: which run, what each asks of the core, and what the core says to them.

use fdash_contracts::{
    FrameJob, ScreenFile, ScreenFileKind, ScreenMessage, ScreenMessageJob, ScreenMessagePlan,
    ScreenMessagePlanState, ScreenMessageSettings, ScreenOpening,
    WsServerMessageScreenChangedPayload,
};
use fdash_screen_model::client::{NotOpened, NotSent, ScreenAsk as Ask};
use fdash_screen_model::drawn::news_text;

use super::page_answers::error_of;
use super::replies::Waiting;
use super::{App, MessageTone};
use crate::core_call::{CoreCall, CoreFailure, CoreReply, PluginAsk, ScreenAsk};
use crate::page::{JobNews, PageAsk, PageJobs, own_screen, page_jobs};
use crate::screen_tab::LiveScreen;
use crate::tab::{TabContent, TabId};
use crate::workspace::Side;

/// What an answer for a session is about.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum ScreenQuestion {
    Opened,
    Sent,
    /// A task that the plugin started with this call.
    Task(u64),
    /// The task to cancel: whether it is one of the plugin's is known then.
    ToCancel(u64),
    Cancelled(u64),
    Followed(u64),
    /// How a job is that went from the list.
    Job {
        last: Box<FrameJob>,
        list: u64,
    },
    /// Nobody waits for it.
    Closed,
}

impl App {
    /// The screen of a tab, while it runs.
    pub fn live_screen(&self, tab: &TabId) -> Option<&LiveScreen> {
        let mut screens = self.screens.iter();
        screens.find(|screen| screen.tab == *tab && !screen.is_closing)
    }

    pub(super) fn screen_mut(&mut self, tab: &TabId) -> Option<&mut LiveScreen> {
        let mut screens = self.screens.iter_mut();
        screens.find(|screen| screen.tab == *tab && !screen.is_closing)
    }

    pub(super) fn active_screen(&mut self) -> Option<&mut LiveScreen> {
        let tab = self.workspace.active_tab().id.clone();
        self.screen_mut(&tab)
    }

    /// The one that runs this session, also when its tab is closed.
    pub(super) fn screen_of(&mut self, session: &str) -> Option<&mut LiveScreen> {
        let mut screens = self.screens.iter_mut();
        screens.find(|screen| screen.client.runs(session))
    }

    /// Starts the screens of shown tabs, ends those without a tab or a plugin, and does what each wants.
    pub(super) fn settle_screens(&mut self) {
        self.end_screens();
        self.start_screens();
        let version = self.jobs.version();
        loop {
            let mut asks = Vec::new();
            let mut about_jobs = Vec::new();
            for screen in &mut self.screens {
                if screen.jobs_told != Some(version) {
                    screen.jobs_told = Some(version);
                    let jobs = page_jobs(self.jobs.all(), &screen.option.plugin_id);
                    let news = screen.jobs.changed(jobs);
                    about_jobs.extend(tell_jobs(screen, news));
                }
                let of = |ask| (screen.tab.clone(), screen.option.clone(), ask);
                asks.extend(screen.client.settle(self.now).into_iter().map(of));
            }
            self.do_job_asks(about_jobs);
            if asks.is_empty() {
                break;
            }
            for (tab, option, ask) in asks {
                self.do_screen_ask(&tab, &option, ask);
            }
        }
        for screen in &mut self.screens {
            screen.settle_focus();
        }
        self.screens.retain(|screen| !screen.client.is_finished());
    }

    fn end_screens(&mut self) {
        let now = self.now;
        for screen in self.screens.iter_mut().filter(|one| !one.is_closing) {
            let tab = self.workspace.find(&screen.tab);
            let shows = |content: &TabContent| matches!(content, TabContent::Page(page) if page.id == screen.option.id);
            let has_tab = tab.is_some_and(|tab| shows(&tab.content));
            let known = own_screen(&self.pages.plugins, &screen.option.id);
            if !has_tab || known.as_ref() != Some(&screen.option) {
                screen.end_edits();
                screen.is_closing = true;
                screen.client.close(has_tab, now);
            }
        }
    }

    fn start_screens(&mut self) {
        for side in Side::BOTH {
            let tab = self.workspace.panel(side).active();
            let TabContent::Page(page) = &tab.content else {
                continue;
            };
            let id = tab.id.clone();
            let option = own_screen(&self.pages.plugins, &page.id);
            if let Some(option) = option.filter(|_| self.live_screen(&id).is_none()) {
                let name = self.next_id();
                let name = format!("{}-s{name}-", self.run_id);
                self.screens.push(LiveScreen::new(id, option, name));
            }
        }
    }

    pub(super) fn ask_screen(&mut self, ask: PluginAsk, session: String, question: ScreenQuestion) {
        self.call(CoreCall::Plugins(ask), Waiting::Screen(session, question));
    }

    fn do_screen_ask(&mut self, tab: &TabId, option: &crate::page::ScreenOption, ask: Ask) {
        let of_screen = |session: &String, ask| PluginAsk::OfScreen {
            plugin: option.plugin_id.clone(),
            screen: option.id.clone(),
            session: session.clone(),
            ask,
        };
        match ask {
            Ask::Open { session } => {
                if let Some(screen) = self.screen_of(&session) {
                    // Another session hears of every job anew.
                    screen.jobs = PageJobs::default();
                    screen.jobs_told = None;
                }
                let ask = of_screen(&session, ScreenAsk::Open(self.opening_of(tab)));
                self.ask_screen(ask, session, ScreenQuestion::Opened);
            }
            Ask::Send { session, messages } => {
                let ask = of_screen(&session, ScreenAsk::Send(messages));
                self.ask_screen(ask, session, ScreenQuestion::Sent);
            }
            Ask::Close { session } => {
                let ask = of_screen(&session, ScreenAsk::Close);
                self.ask_screen(ask, session, ScreenQuestion::Closed);
            }
            Ask::Call { session, call } => self.do_screen_call(tab, session, call),
            Ask::Tell(news) => {
                let text = news_text(&news, &self.say());
                self.tell(text, MessageTone::Error);
            }
        }
    }

    fn opening_of(&self, tab: &TabId) -> ScreenOpening {
        let page = match self.workspace.find(tab).map(|tab| &tab.content) {
            Some(TabContent::Page(page)) => Some(page),
            _ => None,
        };
        let files = page.and_then(|page| page.files.as_ref());
        let files = files.map(|files| {
            let files = files.iter().map(|file| ScreenFile {
                path: file.path.clone(),
                display_name: file.display_name.clone(),
                kind: ScreenFileKind::from_text(file.kind.as_str())
                    .unwrap_or(ScreenFileKind::Other),
            });
            files.collect()
        });
        ScreenOpening {
            files,
            state: page.and_then(|page| page.state.clone()),
            // The app's own texts are English.
            locale: "en".into(),
        }
    }

    pub(super) fn screen_answered(
        &mut self,
        session: &str,
        question: ScreenQuestion,
        result: Result<CoreReply, CoreFailure>,
    ) {
        let now = self.now;
        let failure = result.as_ref().err().cloned();
        let Some(screen) = self.screen_of(session) else {
            return;
        };
        match question {
            ScreenQuestion::Closed => {}
            ScreenQuestion::Opened => {
                let answer = failure.map_or(Ok(()), |why| {
                    Err(if why.code.is_empty() {
                        NotOpened::Unreached
                    } else {
                        NotOpened::Refused(error_of(&why))
                    })
                });
                let is_open = answer.is_ok();
                screen.client.opened(session, answer, now);
                if is_open {
                    let news = screen.jobs.start();
                    let asks = tell_jobs(screen, news);
                    self.do_job_asks(asks);
                }
            }
            ScreenQuestion::Sent => {
                let answer = failure.map_or(Ok(()), |why| {
                    Err(match why.code.as_str() {
                        "NOT_FOUND" => NotSent::Lost,
                        "VALIDATION_ERROR" => NotSent::Refused,
                        _ => NotSent::Unreached,
                    })
                });
                screen.client.sent(session, answer, now);
            }
            question => self.screen_call_answered(session, question, result),
        }
    }

    /// The core told of a session.
    pub(super) fn screen_told(&mut self, news: WsServerMessageScreenChangedPayload) {
        let now = self.now;
        let session = news.session.clone();
        if let Some(screen) = self.screen_of(&session) {
            screen.told(news, now);
        }
    }

    /// Something of what the core told may be lost.
    pub(super) fn screens_missed(&mut self) {
        for screen in &mut self.screens {
            screen.client.resync();
        }
    }

    pub(super) fn screen_settings_changed(&mut self, plugin: &str) {
        for screen in &mut self.screens {
            if screen.option.plugin_id == plugin
                && let Some((_, session)) = screen.client.running()
            {
                session.say(|n| ScreenMessage::Settings(ScreenMessageSettings { n }));
            }
        }
    }

    /// Told to all of them: a screen passes over a plan that it does not wait for.
    pub(super) fn tell_plan(&mut self, plan: &str, state: ScreenMessagePlanState) {
        for screen in &mut self.screens {
            if let Some((_, session)) = screen.client.running() {
                let plan_id = plan.to_owned();
                session.say(|n| ScreenMessage::Plan(ScreenMessagePlan { n, plan_id, state }));
            }
        }
    }

    pub(super) fn next_screen_wake(&self) -> Option<u64> {
        let screens = self.screens.iter();
        screens.filter_map(|screen| screen.client.next_wake()).min()
    }

    /// Asks the core how jobs are that a screen was told of last.
    pub(super) fn do_job_asks(&mut self, asks: Vec<JobAsk>) {
        for JobAsk {
            plugin,
            session,
            last,
            list,
        } in asks
        {
            let ask = PageAsk::FindJob(last.job_id.clone());
            let last = Box::new(last);
            let question = ScreenQuestion::Job { last, list };
            self.ask_screen(PluginAsk::OfPage { plugin, ask }, session, question);
        }
    }
}

pub(super) struct JobAsk {
    plugin: String,
    session: String,
    last: FrameJob,
    list: u64,
}

/// Tells the plugin of its jobs; answers what is to be asked first.
pub(super) fn tell_jobs(screen: &mut LiveScreen, news: Vec<JobNews>) -> Vec<JobAsk> {
    let plugin = &screen.option.plugin_id;
    let Some((id, session)) = screen.client.running() else {
        return Vec::new();
    };
    let mut asks = Vec::new();
    for one in news {
        match one {
            JobNews::Tell(job) => {
                session.say(|n| ScreenMessage::Job(ScreenMessageJob { n, job }));
            }
            JobNews::Ask { last, list } => asks.push(JobAsk {
                plugin: plugin.clone(),
                session: id.to_owned(),
                last,
                list,
            }),
        }
    }
    asks
}
