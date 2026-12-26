//! The plugins' pages in tabs: which are loaded, what each is told, and what the drawing says of the browser that
//! shows them.

use std::collections::{BTreeMap, HashMap};

use fdash_contracts::PluginDto;

use super::App;
use crate::page::{
    Keeper, LiveFrame, PageHost, PageKey, PageKind, PageOption, PageSituation, own_page, page_jobs,
    page_keys, viewer,
};
use crate::tab::{FileView, Tab, TabContent, TabId};
use crate::workspace::Side;

/// How long a page has to say that it is ready.
const START_LIMIT_MS: u64 = 15_000;
/// How many pages stay loaded behind the shown ones: each holds the memory of a document.
const HIDDEN_PAGES: usize = 1;

#[derive(Debug)]
pub(crate) struct Pages {
    pub(crate) keeper: Keeper,
    pub(crate) live: HashMap<u64, LivePage>,
    pub(crate) plugins: Vec<PluginDto>,
    pub(crate) are_known: bool,
    /// The user's viewers by extension.
    pub(crate) choices: HashMap<String, String>,
    pub(crate) look: Vec<(String, String)>,
    /// The tasks that pages started, with the page's tab, until their end was seen.
    pub(crate) tasks: BTreeMap<String, TabId>,
    /// The page that shall have the focus, as the drawing was told last.
    pub(crate) wanted: Option<u64>,
    pub(crate) has_focus: Option<u64>,
    /// The tab whose page gave the focus back.
    pub(crate) left: Option<TabId>,
}

impl Default for Pages {
    fn default() -> Self {
        Self {
            keeper: Keeper::new(HIDDEN_PAGES),
            live: HashMap::new(),
            plugins: Vec::new(),
            are_known: false,
            choices: HashMap::new(),
            look: Vec::new(),
            tasks: BTreeMap::new(),
            wanted: None,
            has_focus: None,
            left: None,
        }
    }
}

/// A page with its browser.
#[derive(Debug)]
pub(crate) struct LivePage {
    pub(crate) tab: TabId,
    pub(crate) option: PageOption,
    /// Known once the browser is there.
    pub(crate) host: Option<PageHost>,
    /// When it must have started.
    pub(crate) deadline: Option<u64>,
    pub(crate) has_failed: bool,
    /// The jobs it was told of last ([`crate::jobs::Jobs::version`]).
    pub(crate) jobs_told: Option<u64>,
}

impl LivePage {
    fn new(tab: TabId, option: PageOption, now: u64) -> Self {
        Self {
            tab,
            option,
            host: None,
            deadline: Some(now + START_LIMIT_MS),
            has_failed: false,
            jobs_told: None,
        }
    }

    pub(crate) fn has_started(&self) -> bool {
        let host = self.host.as_ref();
        host.is_some_and(|host| host.has_started() && !host.is_closed())
    }
}

impl App {
    /// The page a tab shows, unless its plugin is gone or off.
    pub(crate) fn page_of(&self, tab: &Tab) -> Option<PageOption> {
        let plugins = &self.pages.plugins;
        match &tab.content {
            TabContent::File {
                view: FileView::Page { viewer: id, .. },
                ..
            } => viewer(plugins, id),
            TabContent::Page(page) => own_page(plugins, &page.id),
            _ => None,
        }
    }

    fn page_key(&self, tab: &Tab) -> Option<PageKey> {
        let page = self.page_of(tab)?;
        Some(PageKey {
            tab: tab.id.clone(),
            page: format!("{}@{}", page.id, page.plugin_version),
        })
    }

    /// Loads the pages of shown tabs, ends those nobody needs, and tells each what is new to it.
    pub(super) fn settle_pages(&mut self) {
        let shown = Side::BOTH.map(|side| self.workspace.panel(side).active());
        let shown = shown.into_iter().filter_map(|tab| self.page_key(tab));
        let shown: Vec<_> = shown.collect();
        let open = self.workspace.tabs().filter_map(|tab| self.page_key(tab));
        let open: Vec<_> = open.collect();
        self.pages.keeper.tabs(&shown, &open);
        let frames = self.pages.keeper.frames().to_vec();
        let is_live = |id: &u64| frames.iter().any(|frame| frame.id == *id);
        self.pages.live.retain(|id, _| is_live(id));
        self.pages.has_focus = self.pages.has_focus.filter(is_live);
        for frame in &frames {
            self.settle_page(frame);
        }
        self.do_page_steps();
    }

    fn settle_page(&mut self, frame: &LiveFrame) {
        let tab = self.workspace.find(&frame.key.tab);
        let Some(option) = tab.and_then(|tab| self.page_of(tab)) else {
            return;
        };
        let kind = kind_of(tab);
        let now = self.now;
        let new = || LivePage::new(frame.key.tab.clone(), option.clone(), now);
        self.pages.live.entry(frame.id).or_insert_with(new);
        let situation = self.situation(kind, frame.is_visible);
        let (jobs, version) = (self.jobs.all(), self.jobs.version());
        let Some(page) = self.pages.live.get_mut(&frame.id) else {
            return;
        };
        if page.deadline.is_some_and(|deadline| deadline <= now) {
            page.deadline = None;
            page.has_failed = !page.has_started();
        }
        let Some(host) = &mut page.host else {
            return;
        };
        if host.start().situation != situation {
            host.context_changed(situation, None);
        }
        if page.option.rights.runs_tasks && page.jobs_told != Some(version) {
            page.jobs_told = Some(version);
            host.jobs_changed(page_jobs(jobs, &page.option.plugin_id));
        }
    }

    pub(super) fn situation(&self, kind: PageKind, is_shown: bool) -> PageSituation {
        let keys = page_keys(kind, &self.catalogue.keymap, true);
        PageSituation {
            // The app's own texts are English.
            locale: "en".to_owned(),
            app_keys: keys.into_iter().map(|(chord, _)| chord).collect(),
            is_shown,
        }
    }

    /// What a key means while a page has the tab.
    pub(super) fn page_command(&self, tab: &Tab, chord: &str) -> Option<String> {
        let keys = page_keys(kind_of(Some(tab)), &self.catalogue.keymap, true);
        let found = keys.into_iter().find(|(known, _)| known == chord);
        found.map(|(_, command)| command)
    }

    /// Loads the page of a tab again, as a new one.
    pub(super) fn retry_page(&mut self, tab: &str) {
        self.pages.keeper.retry(tab);
    }

    /// The drawing has other colours now.
    pub(super) fn use_page_look(&mut self, look: Vec<(String, String)>) {
        if self.pages.look != look {
            let hosts = self.pages.live.values_mut();
            for host in hosts.filter_map(|page| page.host.as_mut()) {
                host.theme(look.clone());
            }
            self.pages.look = look;
        }
    }

    pub(super) fn plugin_settings_changed(&mut self, plugin: &str) {
        for page in self.pages.live.values_mut() {
            if let Some(host) = page.host.as_mut()
                && page.option.plugin_id == plugin
            {
                let situation = host.start().situation.clone();
                host.context_changed(situation, None);
            }
        }
    }

    /// When a page that did not start is given up.
    pub(super) fn page_deadline(&self) -> Option<u64> {
        let pages = self.pages.live.values();
        pages.filter_map(|page| page.deadline).min()
    }

    pub(crate) fn live_page(&self, tab: &TabId) -> Option<(u64, &LivePage)> {
        let mut pages = self.pages.live.iter();
        pages
            .find(|(_, page)| page.tab == *tab)
            .map(|(id, page)| (*id, page))
    }

    pub(super) fn has_page_failed(&self, tab: &TabId) -> bool {
        self.live_page(tab).is_some_and(|(_, page)| page.has_failed)
    }
}

pub(super) fn kind_of(tab: Option<&Tab>) -> PageKind {
    if tab.is_some_and(Tab::is_file) {
        PageKind::Viewer
    } else {
        PageKind::Own
    }
}
