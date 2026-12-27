//! What the core answers to the questions of pages and about plugins.

use fdash_contracts::{ErrorBody, ErrorCode, FormValuesDto, FrameTaskStartResult, Wire as _};

use super::{App, MessageTone};
use crate::core_call::{CoreFailure, CoreReply, PluginAsk};
use crate::page::{AskId, FoundJob, failure, page_job, page_settings, page_settings_problem};
use crate::tab::TabId;

/// The host of a page and the number it gave its question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Asker {
    pub page: u64,
    pub ask: AskId,
}

/// Whose answer comes, and what is to be done with it.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum PageQuestion {
    Plugins,
    /// The answer goes to the page as it is.
    Passed(Asker),
    Job(Asker),
    Task(Asker, TabId),
    Settings(Asker),
    /// The settings are read to be changed; `is_again` after another change came first.
    SettingsToSave {
        asker: Asker,
        plugin: String,
        values: FormValuesDto,
        is_again: bool,
    },
    SettingsSaved {
        asker: Asker,
        plugin: String,
        values: FormValuesDto,
        is_again: bool,
    },
    /// What a command that a page ran leads to.
    Outcome {
        tab: TabId,
        plugin: String,
    },
    /// The plan of a task; with the page's tab it opens only while the user is there.
    Plan {
        job: String,
        tab: Option<TabId>,
    },
    /// Nobody waits for it.
    Dropped,
}

impl App {
    pub(super) fn page_answered(
        &mut self,
        question: PageQuestion,
        result: Result<CoreReply, CoreFailure>,
    ) {
        match (question, result) {
            (PageQuestion::Plugins, Ok(CoreReply::Plugins(plugins))) => {
                self.pages.plugins = plugins;
                self.pages.are_known = true;
            }
            (PageQuestion::Plugins, Err(failure)) => {
                self.tell(self.reason(&failure), MessageTone::Error);
            }
            (PageQuestion::Passed(asker), Ok(CoreReply::OfPage(answer))) => {
                self.answer_page(asker, Ok(answer));
            }
            (PageQuestion::Job(Asker { page, ask }), result) => {
                let live = self.pages.live.get(&page);
                let plugin = live.map(|page| page.option.plugin_id.clone());
                let found = found_job(result, &plugin.unwrap_or_default());
                if let Some(host) = self.host_mut(page) {
                    host.job_found(ask, found);
                }
            }
            (PageQuestion::Task(asker, tab), Ok(CoreReply::Job(job))) => {
                self.pages.tasks.insert(job.id.clone(), tab);
                let result = FrameTaskStartResult {
                    job_id: job.id.clone(),
                };
                self.submitted(*job, None);
                self.answer_page(asker, Ok(result.to_json()));
            }
            (PageQuestion::Settings(asker), Ok(CoreReply::PluginSettings(settings))) => {
                self.answer_page(asker, Ok(page_settings(&settings).to_json()));
            }
            (
                PageQuestion::SettingsToSave {
                    asker,
                    plugin,
                    values,
                    is_again,
                },
                Ok(CoreReply::PluginSettings(settings)),
            ) => {
                if let Some(problem) = page_settings_problem(&settings.schema, &values) {
                    let refusal = failure(ErrorCode::ValidationError, problem);
                    return self.answer_page(asker, Err(refusal));
                }
                let ask = PluginAsk::SaveSettings {
                    plugin: plugin.clone(),
                    revision: settings.revision,
                    values: values.clone(),
                };
                let question = PageQuestion::SettingsSaved {
                    asker,
                    plugin,
                    values,
                    is_again,
                };
                self.ask_plugins(ask, question);
            }
            (
                PageQuestion::SettingsSaved { asker, .. },
                Ok(CoreReply::PluginSettings(settings)),
            ) => self.answer_page(asker, Ok(page_settings(&settings).to_json())),
            (
                PageQuestion::SettingsSaved {
                    asker,
                    plugin,
                    values,
                    is_again: false,
                },
                Err(failure),
            ) if failure.code == "CONFLICT" => self.read_to_save(asker, plugin, values, true),
            (
                PageQuestion::Passed(asker)
                | PageQuestion::Task(asker, _)
                | PageQuestion::Settings(asker)
                | PageQuestion::SettingsToSave { asker, .. }
                | PageQuestion::SettingsSaved { asker, .. },
                Err(failure),
            ) => self.answer_page(asker, Err(error_of(&failure))),
            (PageQuestion::Outcome { tab, plugin }, result) => {
                self.command_led_to(&tab, &plugin, result);
            }
            (PageQuestion::Plan { job, tab }, result) => self.plan_came(job, tab.as_ref(), result),
            // An answer of another kind than asked cannot come: the exchange made it.
            _ => {}
        }
        self.do_page_steps();
    }
}

pub(super) fn found_job(result: Result<CoreReply, CoreFailure>, plugin: &str) -> FoundJob {
    match result {
        Ok(CoreReply::Job(job)) => page_job(&job, plugin).map_or(FoundJob::Unknown, FoundJob::Job),
        Err(failure) if failure.code == "NOT_FOUND" => FoundJob::Gone,
        _ => FoundJob::Unknown,
    }
}

/// A failure as a page hears of it.
pub(super) fn error_of(why: &CoreFailure) -> ErrorBody {
    let code = ErrorCode::from_text(&why.code).unwrap_or(ErrorCode::IoError);
    failure(code, why.message.as_str())
}
