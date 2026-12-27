//! One question to the core with its answers, from the request to the reply of the app model.

use std::sync::Arc;

use fdash_contracts::{
    CreateFolderPlanRequest, DeletePlanRequest, DirectoryListingDto, Json, ListJobsResponse,
    ListRootsResponse, PlanDto, PluginFileUrlResponse, RenamePlanRequest, RouteName,
    SubmitJobRequest, TransferPlanRequest, UserSettingsResponse, Wire as _, WireText,
};

use super::image_calls::{IMAGE_VIEWER, level_of, offer_of, offer_request, picture_request};
use super::page_calls;
use super::text_calls::{Reading, option_patch, options_of};
use super::{ContentHead, CoreCall, CoreFailure, CoreReply, CoreRequest, JobChange};
use crate::listing::{Entry, NameOrder};
use crate::path_dto::{name_to_dto, to_dto};
use crate::text::{ContentRequest, ScanProgress};

/// The plugin whose texts these are: its settings are the options, its rights those of the scans.
const TEXT_VIEWER: &str = "text-viewer";

/// One question to the core with its answers: a folder comes in several pages.
#[derive(Debug)]
pub struct Exchange {
    call: CoreCall,
    idempotency_key: String,
    cursor: Option<WireText>,
    entries: Vec<Entry>,
    names: Option<NameOrder>,
    /// The content that is coming.
    reading: Option<Reading>,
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
            reading: None,
        }
    }

    pub fn request(&self) -> CoreRequest {
        let read = |route, query: Vec<(&str, WireText)>| CoreRequest::Route {
            route,
            params: None,
            query: (!query.is_empty()).then(|| query.into_iter().collect()),
            body: None,
            base_revision: None,
            idempotency_key: None,
        };
        let change = |route, id: Option<&String>, body| CoreRequest::Route {
            route,
            params: id.map(|id| [("id", WireText::from(id.as_str()))].into_iter().collect()),
            query: None,
            body,
            base_revision: None,
            idempotency_key: Some(self.idempotency_key.clone()),
        };
        let of_plugin = |id: &str| [("id", WireText::from(id))].into_iter().collect();
        match &self.call {
            CoreCall::Settings => read(RouteName::GetSettings, Vec::new()),
            CoreCall::Jobs => read(RouteName::ListJobs, Vec::new()),
            CoreCall::Roots => read(RouteName::ListRoots, Vec::new()),
            CoreCall::List(path) => {
                let mut query = vec![("path", path.to_string().into()), ("hidden", "true".into())];
                query.extend(self.cursor.clone().map(|cursor| ("cursor", cursor)));
                read(RouteName::ListDirectory, query)
            }
            CoreCall::Range { path, from, to } => {
                CoreRequest::Content(ContentRequest::range(path.to_string(), *from, *to))
            }
            CoreCall::Scan(ask) => CoreRequest::Content(ContentRequest::scan(ask)),
            CoreCall::ImagePicture { token } => picture_request(token),
            CoreCall::Plugins(ask) => page_calls::request(ask, &self.idempotency_key),
            CoreCall::TextToken(path) => CoreRequest::Route {
                route: RouteName::PluginTextUrl,
                params: Some(of_plugin(TEXT_VIEWER)),
                query: Some([("path", path.to_string().into())].into_iter().collect()),
                body: None,
                base_revision: None,
                idempotency_key: None,
            },
            CoreCall::ImageOffer {
                path,
                edge,
                with_facts,
            } => offer_request(path, *edge, *with_facts),
            CoreCall::TextOptions | CoreCall::ImageLevel => CoreRequest::Route {
                route: RouteName::GetPluginSettings,
                params: Some(of_plugin(if self.call == CoreCall::ImageLevel {
                    IMAGE_VIEWER
                } else {
                    TEXT_VIEWER
                })),
                query: None,
                body: None,
                base_revision: None,
                idempotency_key: None,
            },
            CoreCall::SaveTextOption {
                revision,
                option,
                is_on,
            } => CoreRequest::Route {
                route: RouteName::UpdatePluginSettings,
                params: Some(of_plugin(TEXT_VIEWER)),
                query: None,
                body: Some(option_patch(*option, *is_on)),
                base_revision: Some(*revision),
                idempotency_key: Some(self.idempotency_key.clone()),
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
            Err(failure) => Some(Err(failure)),
        }
    }

    /// The answer to a [`CoreRequest::Content`] begins.
    pub fn begin(&mut self, head: ContentHead) {
        self.reading = Some(Reading::of(&self.call, head));
    }

    /// Takes a part of the content; how far a scan is when it tells so.
    pub fn take(&mut self, bytes: &[u8]) -> Option<ScanProgress> {
        self.reading.as_mut()?.take(bytes)
    }

    /// The content ended; `is_whole` unless the core gave it up.
    pub fn end(self, is_whole: bool) -> Result<CoreReply, CoreFailure> {
        let ended = CoreFailure::protocol("The core gave up in the middle of a file.");
        let reading = self.reading.filter(|_| is_whole).ok_or(ended)?;
        reading.end()
    }

    fn read(&mut self, json: Json) -> Result<Option<CoreReply>, CoreFailure> {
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
            CoreCall::Plugins(ask) => page_calls::answer(ask, json)?,
            CoreCall::ImageOffer { .. } => offer_of(parse(json)?)?,
            CoreCall::ImageLevel => level_of(parse(json)?),
            CoreCall::Range { .. } | CoreCall::Scan(_) | CoreCall::ImagePicture { .. } => {
                return Err(CoreFailure::protocol("content is no JSON value"));
            }
            CoreCall::TextToken(_) => {
                let answer: PluginFileUrlResponse = parse(json)?;
                CoreReply::TextToken {
                    token: answer.token,
                    seconds: answer.expires_in_seconds,
                }
            }
            CoreCall::TextOptions | CoreCall::SaveTextOption { .. } => options_of(parse(json)?),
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

    fn read_page(&mut self, json: Json) -> Result<Option<CoreReply>, CoreFailure> {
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
            return Err(CoreFailure::protocol("the listing repeats itself"));
        }
        self.cursor = next;
        Ok(None)
    }
}

pub(super) fn parse<T: fdash_contracts::Contract>(json: Json) -> Result<T, String> {
    T::parse(json).map_err(|issues| match issues.first() {
        Some(issue) => format!("{}: {}", issue.path, issue.message),
        None => "not as agreed".to_owned(),
    })
}
