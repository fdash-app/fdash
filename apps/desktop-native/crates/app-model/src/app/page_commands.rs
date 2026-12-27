//! Commands of plugins, from the app's menu or from a page, and what they lead to.

use fdash_contracts::{
    ErrorBody, ErrorCode, HostToFrameInitFilesItem, HostToFrameInitFilesItemKind as FileKind,
    JobDto, PluginCommandDto, PluginCommandResultDto, PluginCommandResultMessageLevel, PluginDto,
    PluginStatus, VfsPathDto,
};
use fdash_domain::VfsPath;
use fdash_json::Json;

use super::page_answers::PageQuestion;
use super::{App, MessageTone};
use crate::core_call::{CoreFailure, CoreReply, PluginAsk};
use crate::folder::RowName;
use crate::jobs::{LabelForm, job_label};
use crate::listing::RowKind;
use crate::page::{PageAnswer, failure, own_page, own_screen};
use crate::path_dto::{from_dto, to_dto};
use crate::place::last_name;
use crate::tab::{OwnPage, Tab, TabContent, TabId};
use crate::workspace::Side;

/// The command of a plugin as a row of a menu.
pub(super) const PLUGIN_COMMAND: &str = "plugin:";

impl App {
    /// The commands of plugins that open a page, as rows of the app's menu: they have no other place here yet.
    pub(super) fn page_commands(&self) -> Vec<String> {
        let is_on = |plugin: &&PluginDto| plugin.status == PluginStatus::Enabled;
        let plugins = self.pages.plugins.iter().filter(is_on);
        let commands = plugins.flat_map(|plugin| &plugin.commands);
        let ids = commands.filter(|command| {
            let page = command.page.as_ref();
            page.is_some_and(|page| self.known_page(&page.to_string_lossy()).is_some())
        });
        ids.map(|command| format!("{PLUGIN_COMMAND}{}", command.id.to_string_lossy()))
            .collect()
    }

    fn plugin_command(&self, id: &str) -> Option<&PluginCommandDto> {
        let commands = self
            .pages
            .plugins
            .iter()
            .flat_map(|plugin| &plugin.commands);
        commands.into_iter().find(|command| command.id == id)
    }

    /// The title of a row [`Self::page_commands`] made.
    pub(crate) fn plugin_command_title(&self, command: &str) -> Option<String> {
        let command = self.plugin_command(command.strip_prefix(PLUGIN_COMMAND)?)?;
        Some(command.title.to_string_lossy().into_owned())
    }

    /// The page or the described screen a command opens, by its id and title.
    fn page_of_command(&self, id: &str) -> Option<(String, String)> {
        self.known_page(&self.plugin_command(id)?.page.as_ref()?.to_string_lossy())
    }

    fn known_page(&self, id: &str) -> Option<(String, String)> {
        let plugins = &self.pages.plugins;
        let page = own_page(plugins, id).map(|page| (page.id, page.title));
        page.or_else(|| own_screen(plugins, id).map(|screen| (screen.id, screen.title)))
    }

    /// Runs a row of the app's menu that opens a page, on what is marked.
    pub(super) fn run_plugin_command(&mut self, id: &str) {
        let Some(page) = self.page_of_command(id) else {
            return;
        };
        let side = self.workspace.active;
        let files = self.chosen_paths(side);
        let files = files.iter().map(|path| {
            let row = self.view(side).and_then(|view| {
                let name = path.name()?;
                view.rows().position(&RowName::Entry(name.clone()))
            });
            let kind = row.and_then(|row| self.view(side)?.rows().kind_at(row));
            file_item(path, kind)
        });
        let files = files.collect();
        // A full panel was told to the user.
        let _ = self.open_page(page, files);
    }

    /// Opens a page in a tab of its own, always a new one, as each has its own files, in the panel opposite the
    /// active tab.
    fn open_page(
        &mut self,
        (id, title): (String, String),
        files: Vec<HostToFrameInitFilesItem>,
    ) -> PageAnswer {
        let opener = self.workspace.active_tab();
        let Some(folder) = opener.place() else {
            let message = format!("The page '{title}' cannot be shown here");
            return Err(failure(ErrorCode::Unsupported, message));
        };
        let content = TabContent::Page(OwnPage {
            id,
            title,
            folder,
            files: Some(files),
            opener: Some(opener.id.clone()),
            state: None,
        });
        let tab = Tab {
            id: self.new_tab_id(),
            locked: false,
            content,
        };
        let side = self.workspace.active.other();
        if self.workspace.open(side, tab, false) {
            Ok(Json::Null)
        } else {
            Err(self.panel_full(side))
        }
    }

    fn panel_full(&mut self, side: Side) -> ErrorBody {
        self.tell_full(side);
        let message = "The panel holds the most tabs it may: close one first";
        failure(ErrorCode::Conflict, message)
    }

    /// Runs a command for a page of its plugin, on the file it shows.
    pub(super) fn run_for_page(&mut self, tab: &TabId, plugin: &str, id: &str) -> PageAnswer {
        if !self.is_in_page(tab) {
            let message =
                "The user is not in this page now: run the command when they press something in it";
            return Err(failure(ErrorCode::Conflict, message));
        }
        let file = self.file_of(tab);
        if let Some(page) = self.page_of_command(id) {
            let files = file.iter().map(|path| file_item(path, Some(RowKind::File)));
            return self.open_page(page, files.collect());
        }
        let ask = PluginAsk::RunCommand {
            plugin: plugin.to_owned(),
            command: id.to_owned(),
            selection: file.into_iter().collect(),
            // A page lists no folder.
            folder: None,
        };
        let question = PageQuestion::Outcome {
            tab: tab.clone(),
            plugin: plugin.to_owned(),
        };
        self.ask_plugins(ask, question);
        Ok(Json::Null)
    }

    /// Shows a folder for a page: a viewer makes way for it, a page of its own stays.
    pub(super) fn open_for_page(&mut self, tab: &TabId, path: &VfsPathDto) -> PageAnswer {
        let Ok(place) = from_dto(path) else {
            return Err(failure(ErrorCode::NotFound, "There is no such place"));
        };
        if self.file_of(tab).is_some() {
            self.go_back_from(tab);
        } else {
            self.workspace.activate(tab);
        }
        let side = self.workspace.active;
        let active = self.workspace.active_tab();
        let needs_tab = active.locked || active.folder().is_none();
        if needs_tab && self.workspace.panel(side).is_full() {
            return Err(self.panel_full(side));
        }
        self.go(Some(place), None);
        Ok(Json::Null)
    }

    /// Shows what a command that a page ran came to. A dialog opens only while the user is still in the page.
    pub(super) fn command_led_to(
        &mut self,
        tab: &TabId,
        plugin: &str,
        result: Result<CoreReply, CoreFailure>,
    ) {
        let outcome = match result {
            Ok(CoreReply::Outcome(outcome)) => *outcome,
            Ok(_) => return,
            Err(failure) => {
                let message = self.reason(&failure);
                let text = self.texts.fill("plugins.failed", &[("message", &message)]);
                return self.tell(text, MessageTone::Error);
            }
        };
        match outcome {
            PluginCommandResultDto::None => {}
            PluginCommandResultDto::Message(message) => {
                let tone = match message.level {
                    PluginCommandResultMessageLevel::Error => MessageTone::Error,
                    _ => MessageTone::Info,
                };
                self.tell(message.text.to_string_lossy().into_owned(), tone);
            }
            PluginCommandResultDto::Task(started) => {
                self.tell_job("plugins.taskStarted", &started.job);
                self.submitted(started.job, None);
            }
            PluginCommandResultDto::Draft(draft) => {
                self.tell_job("plugins.draftCreated", &draft.job);
                self.submitted(draft.job, None);
            }
            PluginCommandResultDto::OpenPath(place) => {
                if let Ok(place) = from_dto(&place.path) {
                    self.go(Some(place), None);
                }
            }
            PluginCommandResultDto::Plan(plan) if self.is_in_page(tab) => {
                self.review(&plan.plan, None);
            }
            PluginCommandResultDto::Plan(plan) => {
                let title = plan.plan.title.to_string_lossy();
                let text = self.texts.fill("plugins.pageLeft", &[("title", &title)]);
                self.tell(text, MessageTone::Error);
                self.ask_plugins(PluginAsk::DiscardPlan(plan.plan.id), PageQuestion::Dropped);
            }
            PluginCommandResultDto::Form(form) => {
                // Forms of plugins are not drawn here yet; the plugin does not wait for an answer.
                let ask = PluginAsk::CancelForm {
                    plugin: plugin.to_owned(),
                    form: form.form.id.to_string_lossy().into_owned(),
                };
                self.ask_plugins(ask, PageQuestion::Dropped);
                let title = form.form.title.to_string_lossy();
                let text = format!("{title}: this app cannot show the form of a plugin yet.");
                self.tell(text, MessageTone::Error);
            }
        }
    }

    fn tell_job(&mut self, key: &str, job: &JobDto) {
        let label = job_label(&job.label, &self.texts, LabelForm::Long);
        let text = self.texts.fill(key, &[("label", &label)]);
        self.tell(text, MessageTone::Info);
    }
}

fn file_item(path: &VfsPath, kind: Option<RowKind>) -> HostToFrameInitFilesItem {
    HostToFrameInitFilesItem {
        path: to_dto(path),
        display_name: last_name(path).into(),
        size: None,
        mime_type: None,
        kind: match kind {
            Some(RowKind::Directory) => FileKind::Directory,
            Some(RowKind::Symlink) => FileKind::Symlink,
            Some(RowKind::Other) => FileKind::Other,
            _ => FileKind::File,
        },
    }
}
