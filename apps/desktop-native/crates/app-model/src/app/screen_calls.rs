//! What the plugin of a screen asks of fdash: tasks, its state, a file to show.

use fdash_contracts::{
    ErrorBody, ErrorCode, FrameJobKind, FrameTaskStartResult, Json, ScreenCall, Wire as _,
};
use fdash_screen_model::client::id_of_call;

use super::App;
use super::page_answers::{error_of, found_job};
use super::screens::{ScreenQuestion, tell_jobs};
use crate::core_call::{CoreFailure, CoreReply, PluginAsk};
use crate::page::{FoundJob, PageAnswer, PageAsk, check_view_state, failure};
use crate::path_dto::from_dto;
use crate::tab::TabId;

const NOT_IN_SCREEN: &str =
    "The user is not in this screen now: ask when they press something in it";
const NO_SUCH_TASK: &str = "This plugin has no such task";

impl App {
    pub(super) fn do_screen_call(&mut self, tab: &TabId, session: String, call: ScreenCall) {
        let id = id_of_call(&call);
        let Some(screen) = self.screen_of(&session) else {
            return;
        };
        let plugin = screen.option.plugin_id.clone();
        let (ask, question) = match call {
            ScreenCall::StartTask(task) => (
                PageAsk::StartTask {
                    task_id: task.task_id,
                    input: task.input,
                    title: task.title,
                },
                ScreenQuestion::Task(id),
            ),
            ScreenCall::CancelTask(task) => (
                PageAsk::FindJob(task.job_id.to_string_lossy().into_owned()),
                ScreenQuestion::ToCancel(id),
            ),
            ScreenCall::FollowTask(task) => (
                PageAsk::FindJob(task.job_id.to_string_lossy().into_owned()),
                ScreenQuestion::Followed(id),
            ),
            call => {
                let answer = self.do_screen_call_here(tab, call);
                return self.answer_screen(&session, id, answer);
            }
        };
        self.ask_screen(PluginAsk::OfPage { plugin, ask }, session, question);
    }

    fn do_screen_call_here(&mut self, tab: &TabId, call: ScreenCall) -> PageAnswer {
        match call {
            ScreenCall::SaveState(saved) => match check_view_state(saved.state) {
                Ok(state) => {
                    let state = Some(state).filter(|state| *state != Json::Null);
                    self.workspace.keep_page_state(tab, state);
                }
                Err(problem) => {
                    return Err(failure(ErrorCode::ValidationError, problem));
                }
            },
            ScreenCall::ShowFile(file) => {
                if !self.is_in_page(tab) {
                    return Err(failure(ErrorCode::Conflict, NOT_IN_SCREEN));
                }
                let Ok(path) = from_dto(&file.path) else {
                    return Err(failure(ErrorCode::NotFound, "There is no such file"));
                };
                if file.open {
                    self.open_path(self.workspace.active, path);
                } else {
                    self.go(path.parent(), path.name().cloned());
                }
            }
            ScreenCall::Close(_) => self.close_tab(tab),
            _ => {
                let message =
                    "The native app has no settings of plugins and no choice of folders yet";
                return Err(failure(ErrorCode::Unsupported, message));
            }
        }
        Ok(Json::Null)
    }

    fn answer_screen(&mut self, session: &str, call: u64, answer: PageAnswer) {
        if let Some(screen) = self.screen_of(session) {
            screen.client.answered(session, call, answer);
        }
    }

    /// The core answered a question that a call of the plugin, or a job, led to.
    pub(super) fn screen_call_answered(
        &mut self,
        session: &str,
        question: ScreenQuestion,
        result: Result<CoreReply, CoreFailure>,
    ) {
        let Some(screen) = self.screen_of(session) else {
            return;
        };
        let (plugin, tab) = (screen.option.plugin_id.clone(), screen.tab.clone());
        let missing = |message: &str| Err(failure(ErrorCode::NotFound, message));
        match (question, result) {
            (ScreenQuestion::Task(call), Ok(CoreReply::Job(job))) => {
                let job_id = job.id.clone();
                self.pages.tasks.insert(job_id.clone(), tab);
                self.submitted(*job, None);
                let started = FrameTaskStartResult {
                    job_id: job_id.clone(),
                };
                self.answer_screen(session, call, Ok(started.to_json()));
                self.screen_job_known(session, &job_id);
            }
            (ScreenQuestion::ToCancel(call), result) => match found_job(result, &plugin) {
                FoundJob::Job(job) if job.kind == FrameJobKind::Task => {
                    let ask = PageAsk::CancelTask(job.job_id);
                    let question = ScreenQuestion::Cancelled(call);
                    let ask = PluginAsk::OfPage { plugin, ask };
                    self.ask_screen(ask, session.to_owned(), question);
                }
                FoundJob::Unknown => self.answer_screen(session, call, Err(not_reached())),
                _ => self.answer_screen(session, call, missing(NO_SUCH_TASK)),
            },
            (ScreenQuestion::Cancelled(call), Ok(_)) => {
                self.answer_screen(session, call, Ok(Json::Null));
            }
            (ScreenQuestion::Followed(call), result) => match found_job(result, &plugin) {
                FoundJob::Job(job) => {
                    self.answer_screen(session, call, Ok(job.to_json()));
                    self.screen_job_known(session, &job.job_id);
                }
                FoundJob::Unknown => self.answer_screen(session, call, Err(not_reached())),
                FoundJob::Gone => {
                    let gone = missing("fdash does not know this job any more");
                    self.answer_screen(session, call, gone);
                }
            },
            (ScreenQuestion::Job { last, list }, result) => {
                let news = screen.jobs.found(*last, list, found_job(result, &plugin));
                let asks = tell_jobs(screen, news);
                self.do_job_asks(asks);
            }
            (ScreenQuestion::Task(call) | ScreenQuestion::Cancelled(call), Err(why)) => {
                self.answer_screen(session, call, Err(error_of(&why)))
            }
            // An answer of another kind than asked cannot come: the exchange made it.
            _ => {}
        }
    }

    fn screen_job_known(&mut self, session: &str, job: &str) {
        if let Some(screen) = self.screen_of(session) {
            let news = screen.jobs.known(job);
            let asks = tell_jobs(screen, news);
            self.do_job_asks(asks);
        }
    }
}

fn not_reached() -> ErrorBody {
    failure(ErrorCode::IoError, "The server was not reached")
}
