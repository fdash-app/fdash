//! Following jobs: refreshing folders when they end, asking what they ask, running their commands.

use fdash_contracts::{JobDto, JobStatusDto};

use super::{App, MessageTone};
use crate::app::replies::Waiting;
use crate::core_call::{CoreCall, JobChange};
use crate::folder::RowName;
use crate::jobs::{JobChanges, LabelForm, error_text, job_label, question_id};
use crate::tab::TabId;

impl App {
    pub(super) fn submitted(&mut self, job: JobDto, lands: Option<(TabId, RowName)>) {
        // Its end may have been told before this answer.
        let known = self.jobs.find(&job.id).cloned();
        if let Some(lands) = lands {
            self.landings.insert(job.id.clone(), lands);
        }
        match known {
            Some(known) => self.land(&known),
            None => self.job_changed(job),
        }
    }

    pub(super) fn job_changed(&mut self, job: JobDto) {
        let changes = self.jobs.update(job, self.now);
        self.jobs_changed(&changes);
    }

    pub(super) fn jobs_changed(&mut self, changes: &JobChanges) {
        for id in &changes.ended {
            let Some(job) = self.jobs.find(id).cloned() else {
                continue;
            };
            if let Some(error) = job
                .error
                .as_ref()
                .filter(|_| job.status == JobStatusDto::Failed)
            {
                let label = job_label(&job.label, &self.texts, LabelForm::Long);
                let message = error.message.to_string_lossy();
                let message = error_text(error.code.as_str(), &message, &self.texts);
                let values = [("label", label.as_str()), ("message", message.as_str())];
                let text = self.texts.fill("jobs.ended.failed", &values);
                self.tell(text, MessageTone::Error);
            }
            self.land(&job);
        }
        if !changes.ended.is_empty() {
            self.refresh_shown();
        }
    }

    /// Puts the cursor on what an ended job made.
    fn land(&mut self, job: &JobDto) {
        let has_ended = matches!(
            job.status,
            JobStatusDto::Succeeded | JobStatusDto::Failed | JobStatusDto::Cancelled
        );
        if !has_ended {
            return;
        }
        if let Some((tab, name)) = self.landings.remove(&job.id)
            && job.status == JobStatusDto::Succeeded
            && let Some((side, _)) = self.workspace.locate(&tab)
            && self.workspace.panel(side).active().id == tab
        {
            self.workspace.set_cursor(side, Some(name));
            self.reveal(side);
        }
    }

    /// Opens the oldest question, unless the user is busy with something or put it off.
    pub(super) fn settle_questions(&mut self) {
        if self.dialog.is_some() || self.menu.is_some() {
            return;
        }
        let waits = |job: &&&JobDto| {
            let id = job.question.as_ref().map(question_id);
            id.is_some_and(|id| !self.put_off.contains(&id))
        };
        let next = self
            .jobs
            .asking()
            .iter()
            .find(waits)
            .map(|job| job.id.clone());
        if let Some(job) = next {
            self.ask(&job);
        }
    }

    pub(super) fn run_job(&mut self, command: &str, job: &str) {
        let change = match command {
            "job.answer" => return self.ask(job),
            "job.reviewPlan" => return self.review_plan_of(job),
            "job.cancel" => JobChange::Cancel,
            "job.remove" | "job.discard" => JobChange::Remove,
            "job.resume" => JobChange::Resume,
            _ => return,
        };
        if change == JobChange::Remove {
            self.jobs.remove(job);
        }
        let request = CoreCall::ChangeJob {
            job: job.to_owned(),
            change,
        };
        self.call(request, Waiting::JobChange);
    }
}
