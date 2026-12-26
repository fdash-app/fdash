//! What the app asks the core, and how each question and its answer travel. A link only carries them: it sends the
//! request of an [`Exchange`] and hands it each answer until it is done, away from the drawing thread.

use std::sync::Arc;

use fdash_contracts::{
    ApiError, JobDto, Json, ListJobsResponse, ListRootsResponse, PlanDto, Record, RouteName,
    UserSettingsDto, UserSettingsResponse, Wire as _, WireText,
};
use fdash_contracts::{
    ConflictPolicyDto, CreateFolderPlanRequest, DeletePlanRequest, DirectoryListingDto,
    RenamePlanRequest, SubmitJobRequest, TransferPlanRequest, TransferPlanRequestKind,
};
use fdash_domain::{EntryName, VfsPath};

use crate::listing::{Entry, NameOrder};
use crate::path_dto::{name_to_dto, to_dto};

/// The most of a file the text viewer shows.
pub const TEXT_LIMIT: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq)]
pub enum CoreCall {
    Settings,
    Jobs,
    Roots,
    List(VfsPath),
    /// The beginning of a file as text.
    Text(VfsPath),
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
    Entries(Arc<[Entry]>),
    Text(String),
    Plan(String),
    Job(Box<JobDto>),
    Done,
}

/// Why the core did not do what it was asked.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CoreFailure {
    /// The code of the contract, such as `NOT_FOUND`; empty when no answer came.
    pub code: String,
    pub message: String,
}

impl CoreFailure {
    pub fn of(error: &ApiError) -> Self {
        Self {
            code: error.error.code.as_str().to_owned(),
            message: error.error.message.to_string_lossy().into_owned(),
        }
    }

    fn protocol(message: impl Into<String>) -> Self {
        Self {
            code: "PROTOCOL_ERROR".to_owned(),
            message: message.into(),
        }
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
        idempotency_key: Option<String>,
    },
    /// The content of a file, by the text form of its path.
    Content { path: String },
}

/// One question to the core with its answers: a folder comes in several pages.
#[derive(Debug)]
pub struct Exchange {
    call: CoreCall,
    idempotency_key: String,
    cursor: Option<WireText>,
    entries: Vec<Entry>,
    names: Option<NameOrder>,
}

impl Exchange {
    /// `idempotency_key` names this one change, so that sending it twice does it once.
    pub fn new(call: CoreCall, idempotency_key: String) -> Self {
        Self {
            call,
            idempotency_key,
            cursor: None,
            entries: Vec::new(),
            names: None,
        }
    }

    pub fn request(&self) -> CoreRequest {
        let read = |route, query: Vec<(&str, WireText)>| CoreRequest::Route {
            route,
            params: None,
            query: (!query.is_empty()).then(|| query.into_iter().collect()),
            body: None,
            idempotency_key: None,
        };
        let change = |route, id: Option<&String>, body| CoreRequest::Route {
            route,
            params: id.map(|id| [("id", WireText::from(id.as_str()))].into_iter().collect()),
            query: None,
            body,
            idempotency_key: Some(self.idempotency_key.clone()),
        };
        match &self.call {
            CoreCall::Settings => read(RouteName::GetSettings, Vec::new()),
            CoreCall::Jobs => read(RouteName::ListJobs, Vec::new()),
            CoreCall::Roots => read(RouteName::ListRoots, Vec::new()),
            CoreCall::List(path) => {
                let mut query = vec![("path", path.to_string().into()), ("hidden", "true".into())];
                query.extend(self.cursor.clone().map(|cursor| ("cursor", cursor)));
                read(RouteName::ListDirectory, query)
            }
            CoreCall::Text(path) => CoreRequest::Content {
                path: path.to_string(),
            },
            CoreCall::Transfer {
                kind,
                sources,
                target,
                policy,
            } => {
                let request = TransferPlanRequest {
                    kind: *kind,
                    sources: sources.iter().map(to_dto).collect(),
                    target_dir: to_dto(target),
                    conflict_policy: *policy,
                };
                change(RouteName::TransferPlan, None, Some(request.to_json()))
            }
            CoreCall::CreateFolder { parent, name } => {
                let request = CreateFolderPlanRequest {
                    parent: to_dto(parent),
                    name: name_to_dto(name),
                };
                change(RouteName::MkdirPlan, None, Some(request.to_json()))
            }
            CoreCall::Rename { path, name } => {
                let request = RenamePlanRequest {
                    path: to_dto(path),
                    new_name: name_to_dto(name),
                };
                change(RouteName::RenamePlan, None, Some(request.to_json()))
            }
            CoreCall::Delete(paths) => {
                let request = DeletePlanRequest {
                    paths: paths.iter().map(to_dto).collect(),
                };
                change(RouteName::DeletePlan, None, Some(request.to_json()))
            }
            CoreCall::Submit { plan } => {
                let request = SubmitJobRequest {
                    plan_id: plan.clone(),
                    excluded_operations: None,
                    separate_hard_links: None,
                };
                change(RouteName::SubmitJob, None, Some(request.to_json()))
            }
            CoreCall::ChangeJob {
                job,
                change: wanted,
            } => {
                let route = match wanted {
                    JobChange::Cancel => RouteName::CancelJob,
                    JobChange::Remove => RouteName::DiscardJob,
                    JobChange::Resume => RouteName::ResumeJob,
                    JobChange::Retry => RouteName::RetryJob,
                };
                change(route, Some(job), None)
            }
            CoreCall::AnswerJob { job, answer } => {
                change(RouteName::AnswerJob, Some(job), Some(answer.clone()))
            }
        }
    }

    /// Reads an answer; `None` asks for the next one with [`Self::request`].
    pub fn answer(&mut self, json: Json) -> Option<Result<CoreReply, CoreFailure>> {
        match self.read(json) {
            Ok(None) => None,
            Ok(Some(reply)) => Some(Ok(reply)),
            Err(message) => Some(Err(CoreFailure::protocol(message))),
        }
    }

    fn read(&mut self, json: Json) -> Result<Option<CoreReply>, String> {
        let reply = match &self.call {
            CoreCall::Settings => {
                let answer: UserSettingsResponse = parse(json)?;
                CoreReply::Settings(Box::new(answer.settings))
            }
            CoreCall::Jobs => CoreReply::Jobs(parse::<ListJobsResponse>(json)?.jobs),
            CoreCall::Roots => {
                let names = NameOrder::new()?;
                let roots = parse::<ListRootsResponse>(json)?.roots;
                let roots = roots.iter().map(|root| names.root(root));
                let entries: Result<Arc<[Entry]>, _> = roots.collect();
                CoreReply::Entries(entries.map_err(|error| error.to_string())?)
            }
            CoreCall::List(_) => return self.read_page(json),
            CoreCall::Text(_) => return Err("a file is no JSON".to_owned()),
            CoreCall::Transfer { .. }
            | CoreCall::CreateFolder { .. }
            | CoreCall::Rename { .. }
            | CoreCall::Delete(_) => CoreReply::Plan(parse::<PlanDto>(json)?.id),
            CoreCall::ChangeJob {
                change: JobChange::Remove,
                ..
            } => CoreReply::Done,
            CoreCall::Submit { .. } | CoreCall::ChangeJob { .. } | CoreCall::AnswerJob { .. } => {
                CoreReply::Job(Box::new(parse(json)?))
            }
        };
        Ok(Some(reply))
    }

    fn read_page(&mut self, json: Json) -> Result<Option<CoreReply>, String> {
        let page: DirectoryListingDto = parse(json)?;
        let names = match self.names.take() {
            Some(names) => names,
            None => NameOrder::new()?,
        };
        self.entries.reserve(page.entries.len());
        for entry in &page.entries {
            self.entries
                .push(names.entry(entry).map_err(|error| error.to_string())?);
        }
        self.names = Some(names);
        let next = page
            .cursor
            .filter(|_| !page.complete)
            .map(|cursor| cursor.to_json());
        let next = next.as_ref().and_then(Json::as_text).cloned();
        if next.is_none() {
            return Ok(Some(CoreReply::Entries(
                std::mem::take(&mut self.entries).into(),
            )));
        }
        if next == self.cursor {
            return Err("the listing repeats itself".to_owned());
        }
        self.cursor = next;
        Ok(None)
    }
}

fn parse<T: fdash_contracts::Contract>(json: Json) -> Result<T, String> {
    T::parse(json).map_err(|issues| match issues.first() {
        Some(issue) => format!("{}: {}", issue.path, issue.message),
        None => "not as agreed".to_owned(),
    })
}
