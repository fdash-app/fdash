//! The review of the plans that plugins propose, and the tasks of pages that leave them.

use fdash_contracts::{
    JobStatusDto, OperationDto, PlanDto, PlanOrigin, ScreenMessagePlanState as PlanState,
    VfsPathDto,
};

use super::page_answers::PageQuestion;
use super::replies::Waiting;
use super::{App, MessageTone};
use crate::core_call::{CoreCall, CoreFailure, CoreReply, JobChange, PluginAsk};
use crate::dialog::{CANCEL, CONFIRM, Dialog, Purpose, Tone};
use crate::jobs::path_text;
use crate::path_dto::name_from_dto;
use crate::tab::TabId;

/// How many operations the review of a plan names.
const LISTED_OPERATIONS: usize = 8;

impl App {
    /// Looks at the tasks of pages that ended: a plan one left opens while the user is in its page and nothing else
    /// is open. Any other waits on the tile of its job.
    pub(super) fn settle_page_tasks(&mut self) {
        let mut ended = Vec::new();
        for (id, tab) in &self.pages.tasks {
            if let Some(job) = self.jobs.find(id).filter(|job| has_ended(job.status)) {
                let is_well = job.status == JobStatusDto::Succeeded;
                let result = job.result.as_ref().filter(|_| is_well);
                let plan = result.and_then(|result| result.plan_id.clone());
                ended.push((id.clone(), tab.clone(), plan));
            }
        }
        let mut is_one_asked = false;
        for (job, tab, plan) in ended {
            self.pages.tasks.remove(&job);
            let Some(plan) = plan else {
                continue;
            };
            if is_one_asked || !self.is_in_page(&tab) {
                self.tell_plan(&plan, PlanState::Waiting);
                continue;
            }
            is_one_asked = true;
            let tab = Some(tab);
            self.ask_plugins(PluginAsk::Plan(plan), PageQuestion::Plan { job, tab });
        }
    }

    /// Opens the plan that waits on the tile of a job.
    pub(super) fn review_plan_of(&mut self, id: &str) {
        let result = self.jobs.find(id).and_then(|job| job.result.as_ref());
        if let Some(plan) = result.and_then(|result| result.plan_id.clone()) {
            let question = PageQuestion::Plan {
                job: id.to_owned(),
                tab: None,
            };
            self.ask_plugins(PluginAsk::Plan(plan), question);
        }
    }

    pub(super) fn plan_came(
        &mut self,
        job: String,
        tab: Option<&TabId>,
        result: Result<CoreReply, CoreFailure>,
    ) {
        match result {
            Ok(CoreReply::PlanToReview(plan)) => {
                let is_free = self.dialog.is_none();
                if tab.map_or(is_free, |tab| self.is_in_page(tab)) {
                    self.review(&plan, Some(job));
                } else {
                    self.tell_plan(&plan.id, PlanState::Waiting);
                }
            }
            Err(failure) => {
                let message = self.reason(&failure);
                let text = self.texts.fill("plugins.failed", &[("message", &message)]);
                self.tell(text, MessageTone::Error);
            }
            Ok(_) => {}
        }
    }

    pub(super) fn review(&mut self, plan: &PlanDto, task: Option<String>) {
        self.tell_plan(&plan.id, PlanState::Shown);
        let title = plan.title.to_string_lossy();
        let purpose = Purpose::Plan {
            plan: plan.id.clone(),
            task,
        };
        let title = self.texts.fill("plugins.planTitle", &[("title", &title)]);
        let mut dialog = Dialog::new(title, purpose);
        if let PlanOrigin::Plugin(origin) = &plan.origin {
            let mut plugins = self.pages.plugins.iter();
            let known = plugins.find(|plugin| plugin.id == origin.plugin_id);
            let name = known.map_or(&origin.plugin_id, |plugin| &plugin.name);
            let name = name.to_string_lossy();
            let text = self.texts.fill("plugins.planBy", &[("plugin", &name)]);
            dialog.lines.push(text);
        }
        let count = plan.operations.len();
        let text = self
            .texts
            .plural("plugins.planOperations", count as u64, &[]);
        dialog.lines.push(text);
        let listed = plan.operations.iter().take(LISTED_OPERATIONS);
        dialog.items = listed
            .map(|operation| self.operation_text(operation))
            .collect();
        let more = count.saturating_sub(LISTED_OPERATIONS);
        if more > 0 {
            let text = self.texts.plural("fileActions.more", more as u64, &[]);
            dialog.items.push(text);
        }
        // Nothing the user does at this moment was meant for a plan that came by itself, so Enter does not run it.
        let cancel = self.texts.get("plugins.cancelPlan");
        let confirm = self.texts.get("plugins.confirmPlan");
        self.dialog = Some(dialog.button(CANCEL, cancel, Tone::Plain).button(
            CONFIRM,
            confirm,
            Tone::Primary,
        ));
    }

    fn operation_text(&self, operation: &OperationDto) -> String {
        let say = |name: &str, values: &[(&str, &str)]| {
            self.texts
                .fill(&format!("plugins.operation.{name}"), values)
        };
        let of = |name: &str, path: &VfsPathDto| say(name, &[("path", &path_text(path))]);
        let between = |name: &str, from: &VfsPathDto, to: &VfsPathDto| {
            say(name, &[("from", &path_text(from)), ("to", &path_text(to))])
        };
        match operation {
            OperationDto::Mkdir(operation) => of("mkdir", &operation.path),
            OperationDto::Delete(operation) => of("delete", &operation.path),
            OperationDto::Copy(operation) => between("copy", &operation.from, &operation.to),
            OperationDto::Move(operation) => between("move", &operation.from, &operation.to),
            OperationDto::Rename(operation) => {
                let name = name_from_dto(&operation.new_name);
                let name = name.map(|name| name.to_string()).unwrap_or_default();
                let path = path_text(&operation.path);
                say("rename", &[("path", &path), ("name", &name)])
            }
            OperationDto::WriteFile(operation) if operation.edit.is_some() => {
                of("editFile", &operation.path)
            }
            OperationDto::WriteFile(operation) => of("writeFile", &operation.path),
            OperationDto::PluginOperation(operation) => {
                let paths = |paths: &[VfsPathDto]| {
                    let paths: Vec<_> = paths.iter().map(path_text).collect();
                    paths.join(", ")
                };
                let values = [
                    ("operation", &*operation.operation_id.to_string_lossy()),
                    ("plugin", &*operation.plugin_id.to_string_lossy()),
                    ("from", &paths(&operation.inputs)),
                    ("to", &paths(&operation.declared_outputs)),
                ];
                say("pluginOperation", &values)
            }
        }
    }

    /// The user does not want the plan.
    pub(super) fn discard_plan(&mut self, plan: String, task: Option<String>) {
        self.tell_plan(&plan, PlanState::Closed);
        self.ask_plugins(PluginAsk::DiscardPlan(plan), PageQuestion::Dropped);
        self.forget_task(task);
    }

    /// Its plan is answered, which is the end of the task.
    pub(super) fn forget_task(&mut self, task: Option<String>) {
        if let Some(job) = task {
            self.jobs.remove(&job);
            let change = JobChange::Remove;
            let request = CoreCall::ChangeJob { job, change };
            self.call(request, Waiting::Page(PageQuestion::Dropped));
        }
    }
}

fn has_ended(status: JobStatusDto) -> bool {
    matches!(
        status,
        JobStatusDto::Succeeded
            | JobStatusDto::Failed
            | JobStatusDto::Cancelled
            | JobStatusDto::Interrupted
    )
}
