//! The jobs of the plugin as the user interface told of them, and the tasks that a screen follows.
use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::future::poll_fn;
use std::task::Poll;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::shared::{SharedCell, call};
use crate::screen::error::{Error, Result};
use crate::screen::ui::Tone;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TaskStatus {
    Draft,
    #[default]
    Queued,
    Running,
    WaitingInput,
    Cancelling,
    Succeeded,
    Failed,
    Cancelled,
    Interrupted,
    /// fdash does not know it any more, so it has ended, and nobody can say how.
    #[serde(other)]
    Unknown,
}

impl TaskStatus {
    pub fn is_running(self) -> bool {
        use TaskStatus::{Cancelling, Draft, Queued, Running, WaitingInput};
        matches!(self, Draft | Queued | Running | WaitingInput | Cancelling)
    }

    /// Of the reason why it gave nothing.
    pub(crate) fn tone(self) -> Tone {
        match self {
            Self::Cancelled => Tone::Info,
            Self::Unknown => Tone::Warning,
            _ => Tone::Error,
        }
    }
}

/// How far a job is.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Progress {
    pub phase: String,
    pub bytes_done: u64,
    pub bytes_total: Option<u64>,
    pub items_done: u64,
    pub items_total: Option<u64>,
    pub current_item: Option<String>,
}

/// A job of the plugin, a task or a plan, as it is now.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Job {
    pub job_id: String,
    /// Of a task.
    pub task_id: Option<String>,
    /// Of a plan.
    pub plan_id: Option<String>,
    pub status: TaskStatus,
    pub progress: Progress,
    /// Why it gave nothing.
    pub error: Option<String>,
}

impl Job {
    /// `job`: `FrameJob` of the contracts.
    pub(crate) fn told(job: &Value) -> Option<Self> {
        let text = |name: &str| job.get(name).and_then(Value::as_str).map(str::to_owned);
        let error = job.get("error").and_then(|error| error.get("message"));
        let status = job.get("status").map(TaskStatus::deserialize);
        let progress = job.get("progress").map(Progress::deserialize);
        Some(Self {
            job_id: text("jobId")?,
            task_id: text("taskId"),
            plan_id: text("planId"),
            status: status.and_then(Result::ok).unwrap_or_default(),
            progress: progress.and_then(Result::ok).unwrap_or_default(),
            error: error.and_then(Value::as_str).map(str::to_owned),
        })
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn tell(&self) -> Value {
        let error = self.error.as_ref();
        let error = error.map(|message| json!({ "code": "PLUGIN_ERROR", "message": message }));
        json!({
            "jobId": self.job_id,
            "taskId": self.task_id,
            "planId": self.plan_id,
            "status": self.status,
            "progress": self.progress,
            "error": error,
        })
    }
}

#[derive(Default)]
pub(crate) struct Jobs {
    known: BTreeMap<String, Job>,
    /// Those that fdash does not know any more.
    unknown: HashSet<String>,
}

impl Jobs {
    pub fn heard(&mut self, job: Job) {
        self.known.insert(job.job_id.clone(), job);
    }

    pub fn is_known(&self, job: &str) -> bool {
        self.known.contains_key(job)
    }

    pub fn is_gone(&mut self, job: &str) {
        self.unknown.insert(job.to_owned());
    }

    pub fn all(&self) -> Vec<Job> {
        self.known.values().cloned().collect()
    }
}

/// A task that the screen started or follows. It always says how the task is now, and a clone is the same task.
#[derive(Clone)]
pub struct Task {
    job: String,
    title: String,
    shared: SharedCell,
}

impl Task {
    pub(crate) fn new(job: &str, title: &str, shared: &SharedCell) -> Self {
        Self {
            job: job.to_owned(),
            title: title.to_owned(),
            shared: SharedCell::clone(shared),
        }
    }

    /// For `cx.follow_task` when the screen is opened again.
    pub fn job_id(&self) -> &str {
        &self.job
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    fn now(&self) -> Job {
        let known = self.shared.borrow().jobs.known.get(&self.job).cloned();
        known.unwrap_or_default()
    }

    pub fn status(&self) -> TaskStatus {
        match self.shared.borrow().jobs.unknown.contains(&self.job) {
            true => TaskStatus::Unknown,
            false => {
                let known = &self.shared.borrow().jobs.known;
                known
                    .get(&self.job)
                    .map_or(TaskStatus::Queued, |job| job.status)
            }
        }
    }

    pub fn is_running(&self) -> bool {
        self.status().is_running()
    }

    pub fn progress(&self) -> Progress {
        self.now().progress
    }

    /// Why it gave nothing: it failed or was cancelled.
    pub fn error(&self) -> Option<String> {
        let otherwise = match self.status() {
            TaskStatus::Unknown => {
                return Some("fdash does not know this task any more".to_owned());
            }
            TaskStatus::Succeeded => return None,
            status if status.is_running() => return None,
            TaskStatus::Failed => "It failed",
            _ => "It was cancelled",
        };
        let error = self.now().error;
        Some(error.unwrap_or_else(|| otherwise.to_owned()))
    }

    /// Ends when the task ended well; fails with the reason when it did not.
    pub async fn done(&self) -> Result {
        poll_fn(|context| {
            if self.is_running() {
                self.shared.borrow_mut().calls.wait(context.waker());
                return Poll::Pending;
            }
            Poll::Ready(())
        })
        .await;
        self.shared.borrow_mut().redraw_soon();
        match self.error() {
            None => Ok(()),
            Some(error) => Err(Error::new(error)),
        }
    }

    pub async fn cancel(&self) -> Result {
        cancel(&self.shared, &self.job).await
    }
}

impl fmt::Debug for Task {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(to, "Task({}, {:?})", self.job, self.status())
    }
}

pub(crate) async fn cancel(shared: &SharedCell, job: &str) -> Result {
    let says = Map::from_iter([("jobId".to_owned(), json!(job))]);
    call(shared, "cancelTask", says).await.map(drop)
}
