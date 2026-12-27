//! The core's answers and news.

use fdash_contracts::{
    ScreenMessagePlanState, UserSettingsDateFormat, UserSettingsDefaultSortDir, UserSettingsDto,
    UserSettingsSizeFormat, UserSettingsTheme, WsServerMessage,
};

use super::images::ImageQuestion;
use super::page_answers::PageQuestion;
use super::screens::ScreenQuestion;
use super::texts::TextQuestion;
use super::{App, MessageTone, ThemeChoice};
use crate::core_call::{CoreCall, CoreFailure, CoreReply, PluginAsk};
use crate::dialog::Purpose;
use crate::folder::{RowName, SortKey};
use crate::format::DateStyle;
use crate::jobs::error_text;
use crate::path_dto::from_dto;
use crate::tab::TabId;

/// What an answer is for.
#[derive(Debug, Clone)]
pub(super) enum Waiting {
    Settings,
    Jobs,
    Folder(TabId),
    Text(TabId, TextQuestion),
    TextOptions,
    SavedTextOption,
    Image(TabId, ImageQuestion),
    ImageLevel,
    Page(PageQuestion),
    /// For a session of a described screen.
    Screen(String, ScreenQuestion),
    /// The plan of what the open dialog asked for, and where the cursor goes when it is done.
    Plan {
        lands: Option<(TabId, RowName)>,
    },
    Submit {
        lands: Option<(TabId, RowName)>,
    },
    JobChange,
    Answer,
}

impl App {
    pub(super) fn connected(&mut self) {
        self.is_connected = true;
        self.call(CoreCall::Settings, Waiting::Settings);
        self.call(CoreCall::Jobs, Waiting::Jobs);
        self.ask_text_options();
        self.ask_image_level();
        self.ask_plugins(PluginAsk::List, PageQuestion::Plugins);
        self.refresh_shown();
        self.screens_missed();
    }

    pub(super) fn reply(&mut self, call: u64, result: Result<CoreReply, CoreFailure>) {
        let Some(waiting) = self.waiting.remove(&call) else {
            return;
        };
        match (waiting, result) {
            (Waiting::Settings, Ok(CoreReply::Settings(settings))) => self.use_settings(&settings),
            (Waiting::Jobs, Ok(CoreReply::Jobs(jobs))) => self.jobs.replace_all(jobs),
            (Waiting::Folder(tab), Ok(CoreReply::Entries { entries, tag })) => {
                self.listed(&tab, call, entries, tag);
            }
            (Waiting::Folder(tab), Ok(CoreReply::SameEntries)) => self.is_as_before(&tab, call),
            (Waiting::Folder(tab), Err(failure)) => self.not_listed(&tab, call, &failure),
            (Waiting::Text(tab, question), result) => self.text_answered(&tab, question, result),
            (Waiting::TextOptions, result) => self.options_answered(result),
            (Waiting::SavedTextOption, result) => self.option_saved(result),
            (Waiting::Image(tab, question), result) => {
                self.image_answered(&tab, question, call, result);
            }
            (Waiting::Page(question), result) => self.page_answered(question, result),
            (Waiting::Screen(session, question), result) => {
                self.screen_answered(&session, question, result);
            }
            (Waiting::ImageLevel, Ok(CoreReply::ImageLevel(level))) => self.image_level = level,
            // Without the plugin its usual level holds.
            (Waiting::ImageLevel, Err(_)) => {}
            (Waiting::Plan { lands }, Ok(CoreReply::Plan(plan))) => {
                self.call(CoreCall::Submit { plan }, Waiting::Submit { lands });
            }
            (Waiting::Submit { lands }, Ok(CoreReply::Job(job))) => {
                let dialog = self.dialog.take();
                if let Some(Purpose::Plan { plan, task }) = dialog.map(|dialog| dialog.purpose) {
                    self.tell_plan(&plan, ScreenMessagePlanState::Started);
                    self.forget_task(task);
                }
                self.submitted(*job, lands);
            }
            (Waiting::Plan { .. } | Waiting::Submit { .. } | Waiting::Answer, Err(failure)) => {
                self.dialog_failed(&failure);
            }
            (Waiting::Answer, Ok(CoreReply::Job(job))) => {
                self.dialog = None;
                self.job_changed(*job);
            }
            (Waiting::JobChange, Ok(CoreReply::Job(job))) => self.job_changed(*job),
            (Waiting::JobChange, Err(failure)) => {
                let message = self.reason(&failure);
                let text = self
                    .texts
                    .fill("jobs.actionFailed", &[("message", &message)]);
                self.tell(text, MessageTone::Error);
            }
            (Waiting::Settings | Waiting::Jobs, Err(failure)) => {
                self.tell(self.reason(&failure), MessageTone::Error);
            }
            // An answer of another kind than asked cannot come: the exchange made it.
            (_, Ok(_)) => {}
        }
    }

    pub(super) fn reason(&self, failure: &CoreFailure) -> String {
        error_text(&failure.code, &failure.message, &self.texts)
    }

    pub(super) fn told(&mut self, message: WsServerMessage) {
        match message {
            // Something was missed: ask again.
            WsServerMessage::Resync(_) => self.connected(),
            WsServerMessage::SettingsChanged(_) => {
                self.call(CoreCall::Settings, Waiting::Settings);
            }
            WsServerMessage::PluginsChanged(_) => {
                self.ask_plugins(PluginAsk::List, PageQuestion::Plugins);
            }
            WsServerMessage::PluginSettingsChanged(message) => {
                let plugin = message.payload.plugin_id.to_string_lossy();
                self.plugin_settings_changed(&plugin);
                self.screen_settings_changed(&plugin);
                self.ask_text_options();
                self.ask_image_level();
            }
            WsServerMessage::ScreenChanged(message) => self.screen_told(message.payload),
            message => {
                let changes = self.jobs.apply(message, self.now);
                self.jobs_changed(&changes);
            }
        }
    }

    fn use_settings(&mut self, settings: &UserSettingsDto) {
        self.theme = match settings.theme {
            UserSettingsTheme::System => ThemeChoice::System,
            UserSettingsTheme::Light => ThemeChoice::Light,
            UserSettingsTheme::Dark => ThemeChoice::Dark,
        };
        self.formats.dates = match settings.date_format {
            UserSettingsDateFormat::Locale => DateStyle::DayFirst,
            UserSettingsDateFormat::Iso => DateStyle::Iso,
        };
        self.formats.is_binary = settings.size_format == UserSettingsSizeFormat::Binary;
        self.defaults.show_hidden = settings.show_hidden;
        self.defaults.sort.descending =
            settings.default_sort.dir == UserSettingsDefaultSortDir::Desc;
        if let Some(key) = SortKey::from_text(settings.default_sort.key.as_str()) {
            self.defaults.sort.key = key;
        }
        if let Some(home) = settings
            .home_folder
            .as_ref()
            .and_then(|path| from_dto(path).ok())
        {
            self.home = Some(home);
        }
        let choices = settings.default_viewers.iter();
        let choices = choices
            .map(|(extension, viewer)| (extension.to_string_lossy().into_owned(), viewer.clone()));
        self.pages.choices = choices.collect();
        for (command, chords) in &settings.keymap {
            let chords: Vec<_> = chords
                .iter()
                .map(|chord| chord.to_string_lossy().into_owned())
                .collect();
            self.catalogue
                .keymap
                .bind(command.to_string_lossy().into_owned(), &chords);
        }
    }
}
