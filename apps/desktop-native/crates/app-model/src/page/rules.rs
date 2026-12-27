//! Which calls a page may make, and how a refusal reads (web-core's `FrameAnswers`).

use fdash_contracts::{
    Contract, ErrorBody, ErrorCode, FRAME_RPC, FrameCall, FrameFileUrlParams,
    FrameInvokeCommandParams, FrameKvDeleteParams, FrameKvGetParams, FrameKvListParams,
    FrameKvSetParams, FrameListDirectoryParams, FrameOpenPathParams, FrameRenditionUrlParams,
    FrameSettingsGetParams, FrameSettingsSetParams, FrameShowMessageParams, FrameStatParams,
    FrameStateSaveParams, FrameTaskCancelParams, FrameTaskStartParams, FrameTextUrlParams,
    FrameToHostRpcCallMethod as Method, FrameViewerShowingParams, HostToFrameInitSlot, VfsPathDto,
};
use fdash_json::Json;

use super::calls::{DataCall, PageAnswer, PageAsk, PageCall, failure};
use super::checked_json::{check_page_data, check_task_input, check_view_state};
use super::host::{PageRights, PageStart};
use super::news::PageJobs;

const NO_FILES_IN_TABS: &str = "A page in a tab of its own cannot read files: hand them to a task";
const NO_FILES: &str = "This plugin may not read files";
const NO_TASKS: &str = "This plugin does not list frame.tasks in its manifest";
const OWN_COMMANDS: &str = "A page may run only its own plugin's commands";
const ONLY_VIEWERS_SHOW: &str = "Only a viewer shows a file";
const OTHER_FOLDER: &str = "A viewer shows only files of the folder it was opened in";
const WRONG_STATE: &str = "A viewer saves the state of a file, a page in a tab that of its tab";
const NO_NEIGHBOURS: &str = "This fdash does not tell the files around one";
const NO_SUCH_TASK: &str = "This plugin has no such task";

/// What a page is not offered here: it lists the folder itself then.
pub(super) const NOT_OFFERED: &[Method] = &[Method::ViewerNeighbours];

/// What a page's call may lead to.
pub(super) struct Rules<'a> {
    pub start: &'a PageStart,
    pub rights: PageRights,
    pub jobs: &'a PageJobs,
}

impl Rules<'_> {
    pub fn check(&self, method: Method, params: Json) -> Result<PageCall, ErrorBody> {
        let read = Params { method, params };
        // What the params are is said first, whatever the page may do.
        match method {
            Method::ListDirectory => {
                let params: FrameListDirectoryParams = read.parse()?;
                self.may_read()?;
                Ok(PageAsk::ListDirectory {
                    path: params.path,
                    cursor: params.cursor,
                }
                .into())
            }
            Method::Stat => {
                let params: FrameStatParams = read.parse()?;
                self.may_read()?;
                Ok(PageAsk::Stat(params.path).into())
            }
            Method::FileUrl => {
                let params: FrameFileUrlParams = read.parse()?;
                self.may_read()?;
                Ok(PageAsk::FileUrl(params.path).into())
            }
            Method::TextUrl => {
                let params: FrameTextUrlParams = read.parse()?;
                self.may_read()?;
                Ok(PageAsk::TextUrl(params.path).into())
            }
            Method::RenditionUrl => {
                let params: FrameRenditionUrlParams = read.parse()?;
                self.may_read()?;
                Ok(PageAsk::Rendition {
                    path: params.path,
                    edge: params.edge,
                    with_facts: false,
                }
                .into())
            }
            Method::InvokeCommand => self.command(read.parse()?),
            Method::OpenPath => {
                let params: FrameOpenPathParams = read.parse()?;
                Ok(PageCall::OpenPath(params.path))
            }
            Method::ShowMessage => {
                let params: FrameShowMessageParams = read.parse()?;
                Ok(PageCall::ShowMessage {
                    level: params.level,
                    text: params.text,
                })
            }
            Method::ViewerShowing => self.showing(read.parse()?),
            Method::ViewerNeighbours => Err(failure(ErrorCode::Unsupported, NO_NEIGHBOURS)),
            Method::SettingsGet => read
                .parse::<FrameSettingsGetParams>()
                .map(|_| PageCall::Settings),
            Method::SettingsSet => {
                let params: FrameSettingsSetParams = read.parse()?;
                Ok(PageCall::SaveSettings(params.values))
            }
            Method::StateSave => self.state(read.parse()?),
            Method::TaskStart => self.task(read.parse()?),
            Method::TaskCancel => {
                let params: FrameTaskCancelParams = read.parse()?;
                self.may_run_tasks()?;
                if !self.jobs.has_task(&params.job_id) {
                    return Err(failure(ErrorCode::NotFound, NO_SUCH_TASK));
                }
                Ok(PageAsk::CancelTask(params.job_id).into())
            }
            Method::KvGet | Method::KvSet | Method::KvDelete | Method::KvList => {
                data(method, read).map(|call| PageAsk::Data(call).into())
            }
        }
    }

    fn may_read(&self) -> Result<(), ErrorBody> {
        if self.start.slot == HostToFrameInitSlot::Tab {
            return Err(failure(ErrorCode::Unsupported, NO_FILES_IN_TABS));
        }
        if !self.rights.reads_files {
            return Err(failure(ErrorCode::PermissionDenied, NO_FILES));
        }
        Ok(())
    }

    fn may_run_tasks(&self) -> Result<(), ErrorBody> {
        if self.rights.runs_tasks {
            Ok(())
        } else {
            Err(failure(ErrorCode::PermissionDenied, NO_TASKS))
        }
    }

    fn command(&self, params: FrameInvokeCommandParams) -> Result<PageCall, ErrorBody> {
        let id = params.command_id.to_string_lossy();
        let of_plugin = id
            .strip_prefix(self.start.plugin_id.as_str())
            .is_some_and(|rest| rest.starts_with('.'));
        if !of_plugin {
            return Err(failure(ErrorCode::PermissionDenied, OWN_COMMANDS));
        }
        Ok(PageCall::InvokeCommand(params.command_id))
    }

    fn showing(&self, params: FrameViewerShowingParams) -> Result<PageCall, ErrorBody> {
        let file = self.start.file.as_ref();
        let opened = file.filter(|_| self.start.slot == HostToFrameInitSlot::Viewer);
        let Some(opened) = opened else {
            return Err(failure(ErrorCode::PermissionDenied, ONLY_VIEWERS_SHOW));
        };
        if !is_beside(&params.path, &opened.path) {
            return Err(failure(ErrorCode::PermissionDenied, OTHER_FOLDER));
        }
        Ok(PageCall::Showing(params.path))
    }

    fn state(&self, params: FrameStateSaveParams) -> Result<PageCall, ErrorBody> {
        let is_of_tab = self.start.slot == HostToFrameInitSlot::Tab;
        if params.path.is_none() != is_of_tab {
            return Err(failure(ErrorCode::ValidationError, WRONG_STATE));
        }
        Ok(PageCall::SaveState {
            path: params.path,
            state: check_view_state(params.state).map_err(invalid)?,
        })
    }

    fn task(&self, params: FrameTaskStartParams) -> Result<PageCall, ErrorBody> {
        self.may_run_tasks()?;
        Ok(PageAsk::StartTask {
            task_id: params.task_id,
            input: check_task_input(params.input).map_err(invalid)?,
            title: params.title,
        }
        .into())
    }
}

struct Params {
    method: Method,
    params: Json,
}

impl Params {
    fn parse<T: Contract>(self) -> Result<T, ErrorBody> {
        T::parse(self.params)
            .map_err(|_| invalid(format!("Invalid params of {}", self.method.as_str())))
    }
}

fn invalid(message: String) -> ErrorBody {
    failure(ErrorCode::ValidationError, message)
}

fn data(method: Method, read: Params) -> Result<DataCall, ErrorBody> {
    match method {
        Method::KvGet => read
            .parse()
            .map(|FrameKvGetParams { key }| DataCall::Get(key)),
        Method::KvSet => {
            let FrameKvSetParams { key, value } = read.parse()?;
            let value = check_page_data(value).map_err(invalid)?;
            Ok(DataCall::Set(key, value))
        }
        Method::KvDelete => read
            .parse()
            .map(|FrameKvDeleteParams { key }| DataCall::Delete(key)),
        _ => read
            .parse()
            .map(|FrameKvListParams { prefix }| DataCall::List(prefix)),
    }
}

/// Whether `path` names a file in the folder of `file`.
fn is_beside(path: &VfsPathDto, file: &VfsPathDto) -> bool {
    let parent = |of: &VfsPathDto| of.segments.split_last().map(|(_, parent)| parent.to_vec());
    path.root_id == file.root_id
        && path.mount == file.mount
        && parent(path).is_some_and(|folder| Some(folder) == parent(file))
}

/// The app's answer as the page gets it: a result only of the call's shape.
pub(super) fn checked_answer(method: Method, answer: PageAnswer) -> PageAnswer {
    let name = method.as_str();
    let call: Option<&FrameCall> = FRAME_RPC.iter().find(|call| call.name == name);
    let result = answer?;
    call.and_then(|call| (call.normalize_result)(call.result, result).ok())
        .ok_or_else(|| {
            let message = format!("fdash answered {name} with an invalid result");
            failure(ErrorCode::ProtocolError, message)
        })
}
