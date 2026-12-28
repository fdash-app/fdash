//! The jobs of the plugin as the user interface told of them, and the tasks that a screen follows.
use std::fmt;
use std::future::poll_fn;
use std::task::Poll;

use serde_json::Value;

use super::shared::{SharedCell, call};
use crate::screen::by_name::ByName;
use crate::screen::error::{Error, Result};
use crate::screen::ui::Tone;
use crate::screen::wire::object;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
    Unknown,
}

/// What fdash calls each.
const NAMES: [(TaskStatus, &str); 9] = [
    (TaskStatus::Draft, "draft"),
    (TaskStatus::Queued, "queued"),
    (TaskStatus::Running, "running"),
    (TaskStatus::WaitingInput, "waitingInput"),
    (TaskStatus::Cancelling, "cancelling"),
    (TaskStatus::Succeeded, "succeeded"),
    (TaskStatus::Failed, "failed"),
    (TaskStatus::Cancelled, "cancelled"),
    (TaskStatus::Interrupted, "interrupted"),
];

impl TaskStatus {
    fn told(name: &str) -> Self {
        let known = NAMES.iter().find(|(_, known)| *known == name);
        known.map_or(Self::Unknown, |(status, _)| *status)
    }

    #[cfg(any(test, feature = "testing"))]
    fn name(self) -> &'static str {
        let known = NAMES.iter().find(|(status, _)| *status == self);
        known.map_or("unknown", |(_, name)| name)
    }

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
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Progress {
    pub phase: String,
    pub bytes_done: u64,
    pub bytes_total: Option<u64>,
    pub items_done: u64,
    pub items_total: Option<u64>,
    pub current_item: Option<String>,
}

impl Progress {
    /// `progress`: `JobProgress` of the contracts.
    fn told(progress: &Value) -> Self {
        let text = |name: &str| progress.get(name).and_then(Value::as_str);
        let number = |name: &str| progress.get(name).and_then(Value::as_u64);
        Self {
            phase: text("phase").unwrap_or_default().to_owned(),
            bytes_done: number("bytesDone").unwrap_or_default(),
            bytes_total: number("bytesTotal"),
            items_done: number("itemsDone").unwrap_or_default(),
            items_total: number("itemsTotal"),
            current_item: text("currentItem").map(str::to_owned),
        }
    }

    #[cfg(any(test, feature = "testing"))]
    fn tell(&self) -> Value {
        serde_json::json!({
            "phase": self.phase,
            "bytesDone": self.bytes_done,
            "bytesTotal": self.bytes_total,
            "itemsDone": self.items_done,
            "itemsTotal": self.items_total,
            "currentItem": self.current_item,
        })
    }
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
        Some(Self {
            job_id: text("jobId")?,
            task_id: text("taskId"),
            plan_id: text("planId"),
            status: text("status").map_or_else(TaskStatus::default, |name| TaskStatus::told(&name)),
            progress: job.get("progress").map(Progress::told).unwrap_or_default(),
            error: error.and_then(Value::as_str).map(str::to_owned),
        })
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn tell(&self) -> Value {
        let error = self.error.as_ref();
        let error =
            error.map(|message| serde_json::json!({ "code": "PLUGIN_ERROR", "message": message }));
        serde_json::json!({
            "jobId": self.job_id,
            "taskId": self.task_id,
            "planId": self.plan_id,
            "status": self.status.name(),
            "progress": self.progress.tell(),
            "error": error,
        })
    }
}

#[derive(Default)]
pub(crate) struct Jobs {
    known: ByName<Job>,
    /// Those that fdash does not know any more.
    unknown: Vec<String>,
}

impl Jobs {
    pub fn heard(&mut self, job: Job) {
        let id = job.job_id.clone();
        self.known.put(&id, job);
    }

    pub fn is_known(&self, job: &str) -> bool {
        self.known.get(job).is_some()
    }

    pub fn is_gone(&mut self, job: &str) {
        self.unknown.push(job.to_owned());
    }

    pub fn all(&self) -> Vec<Job> {
        self.known.iter().map(|(_, job)| job.clone()).collect()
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
    let says = object(vec![("jobId", job.into())]);
    call(shared, "cancelTask", says).await.map(drop)
}
