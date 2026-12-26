//! What the pages ask: the core's part goes there, the rest is done here at once.

use fdash_contracts::{FormValuesDto, FrameShowMessageParamsLevel, Wire as _};
use fdash_domain::VfsPath;
use fdash_json::Json;

use super::page_answers::{Asker, PageQuestion};
use super::replies::Waiting;
use super::{App, Effect, MessageTone};
use crate::core_call::{CoreCall, PluginAsk};
use crate::page::{PageAnswer, PageAsk, PageCall, PageHost, PageStep};
use crate::path_dto::from_dto;
use crate::tab::{FileView, TabContent, TabId};

impl App {
    pub(super) fn ask_plugins(&mut self, ask: PluginAsk, question: PageQuestion) {
        self.call(CoreCall::Plugins(ask), Waiting::Page(question));
    }

    /// Carries out what the hosts of all pages want done.
    pub(super) fn do_page_steps(&mut self) {
        let mut ids: Vec<_> = self.pages.live.keys().copied().collect();
        ids.sort_unstable();
        for page in ids {
            // An answer given at once brings further steps.
            while let Some(steps) = self.page_steps(page) {
                for step in steps {
                    self.do_page_step(page, step);
                }
            }
        }
    }

    fn page_steps(&mut self, page: u64) -> Option<Vec<PageStep>> {
        let host = self.pages.live.get_mut(&page)?.host.as_mut()?;
        Some(host.take_steps()).filter(|steps| !steps.is_empty())
    }

    fn do_page_step(&mut self, page: u64, step: PageStep) {
        let Some(tab) = self.pages.live.get(&page).map(|page| page.tab.clone()) else {
            return;
        };
        match step {
            PageStep::Post(message) => {
                let message = message.to_json().to_text();
                self.effects.push(Effect::PostToPage { page, message });
            }
            PageStep::Key(chord) => {
                let shown = self.workspace.find(&tab);
                let command = shown.and_then(|tab| self.page_command(tab, &chord));
                if let Some(command) = command {
                    self.workspace.activate(&tab);
                    self.run(&command);
                }
            }
            PageStep::FocusLeaves => self.leave_page(tab),
            PageStep::Ask { ask, call } => {
                let asker = Asker { page, ask };
                if let Some(answer) = self.page_called(asker, &tab, call) {
                    self.answer_page(asker, answer);
                }
            }
        }
    }

    /// Answers at once, or `None` when the core is asked first.
    fn page_called(&mut self, asker: Asker, tab: &TabId, call: PageCall) -> Option<PageAnswer> {
        let plugin = self.pages.live.get(&asker.page)?.option.plugin_id.clone();
        match call {
            PageCall::Core(ask) => {
                let question = match &ask {
                    PageAsk::FindJob(_) => PageQuestion::Job(asker),
                    PageAsk::StartTask { .. } => PageQuestion::Task(asker, tab.clone()),
                    _ => PageQuestion::Passed(asker),
                };
                self.ask_plugins(PluginAsk::OfPage { plugin, ask }, question);
                return None;
            }
            PageCall::Settings => {
                self.ask_plugins(PluginAsk::Settings(plugin), PageQuestion::Settings(asker));
                return None;
            }
            PageCall::SaveSettings(values) => {
                self.read_to_save(asker, plugin, values, false);
                return None;
            }
            PageCall::SaveState { path, state } => {
                let path = path.and_then(|path| from_dto(&path).ok());
                self.keep_page_state(tab, path.as_ref(), state);
            }
            PageCall::Showing(path) => {
                if let Ok(path) = from_dto(&path) {
                    self.show_other_file(tab, path);
                }
            }
            PageCall::ShowMessage { level, text } => {
                let tone = match level {
                    FrameShowMessageParamsLevel::Error => MessageTone::Error,
                    _ => MessageTone::Info,
                };
                self.tell(text.to_string_lossy().into_owned(), tone);
            }
            PageCall::OpenPath(path) => return Some(self.open_for_page(tab, &path)),
            PageCall::InvokeCommand(command) => {
                return Some(self.run_for_page(tab, &plugin, &command.to_string_lossy()));
            }
        }
        Some(Ok(Json::Null))
    }

    /// Keeps where the user is in the file the viewer shows now; what comes late for another file is dropped.
    fn keep_page_state(&mut self, tab: &TabId, path: Option<&VfsPath>, state: Json) {
        let state = Some(state).filter(|state| *state != Json::Null);
        let content = self.workspace.find(tab).map(|tab| &tab.content);
        match (content, path) {
            (Some(TabContent::Page(_)), None) => self.workspace.keep_page_state(tab, state),
            (
                Some(TabContent::File {
                    path: now,
                    view: FileView::Page { viewer, .. },
                    ..
                }),
                Some(path),
            ) if now == path => {
                let viewer = viewer.clone();
                let view = FileView::Page { viewer, state };
                self.workspace.keep_view(tab, path.clone(), view);
            }
            _ => {}
        }
    }

    /// The viewer went to another file of its folder by itself; the list it was opened from follows.
    fn show_other_file(&mut self, tab: &TabId, path: VfsPath) {
        let content = self.workspace.find(tab).map(|tab| &tab.content);
        let Some(TabContent::File {
            path: now,
            view: FileView::Page { viewer, .. },
            ..
        }) = content
        else {
            return;
        };
        if *now != path {
            let view = FileView::Page {
                viewer: viewer.clone(),
                state: None,
            };
            self.follow_file(tab, &path);
            self.workspace.keep_view(tab, path, view);
        }
    }

    pub(super) fn read_to_save(
        &mut self,
        asker: Asker,
        plugin: String,
        values: FormValuesDto,
        is_again: bool,
    ) {
        let question = PageQuestion::SettingsToSave {
            asker,
            plugin: plugin.clone(),
            values,
            is_again,
        };
        self.ask_plugins(PluginAsk::Settings(plugin), question);
    }

    pub(super) fn answer_page(&mut self, Asker { page, ask }: Asker, answer: PageAnswer) {
        if let Some(host) = self.host_mut(page) {
            host.answered(ask, answer);
        }
    }

    pub(super) fn host_mut(&mut self, page: u64) -> Option<&mut PageHost> {
        self.pages.live.get_mut(&page)?.host.as_mut()
    }

    /// The file a viewer's page shows.
    pub(super) fn file_of(&self, tab: &TabId) -> Option<VfsPath> {
        match &self.workspace.find(tab)?.content {
            TabContent::File { path, .. } => Some(path.clone()),
            _ => None,
        }
    }
}
