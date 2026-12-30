//! The jobs in memory and the order in which they change: one turn at a time. The other files of this folder
//! add what happens in a turn.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use fdash_domain::{DomainError, DomainErrorCode, Job};
use futures_util::FutureExt as _;
use tokio::sync::{OwnedMutexGuard, oneshot};

use super::JobCoordinatorDeps;
use super::state::State;
use crate::{CoreEvent, RunningJobsListener};

/// The coordinator's parts share it.
pub(super) struct Coordination {
    pub(super) deps: JobCoordinatorDeps,
    /// Changed only in a [`Turn`], except the progress of an upload. Never locked across an await, so
    /// `live` answers while a request runs.
    state: Mutex<State>,
    /// Fair: whoever asked first gets the next turn.
    turns: Arc<tokio::sync::Mutex<()>>,
    listeners: Mutex<Listeners>,
    end_listeners: Mutex<Vec<JobEndListener>>,
}

/// Told of every job that has ended or was interrupted, in a turn: it must not wait, nor ask for jobs.
pub type JobEndListener = Arc<dyn Fn(&Job) + Send + Sync>;

#[derive(Default)]
struct Listeners {
    all: Vec<RunningJobsListener>,
    last_count: usize,
}

/// The right to change jobs, held by one request or worker event at a time. At its end the listeners
/// hear a new number of running jobs.
pub(super) struct Turn {
    jobs: Arc<Coordination>,
    _place: OwnedMutexGuard<()>,
}

impl Drop for Turn {
    fn drop(&mut self) {
        self.jobs.report();
    }
}

impl Coordination {
    pub(super) fn new(deps: JobCoordinatorDeps) -> Self {
        Self {
            deps,
            state: Mutex::default(),
            turns: Arc::default(),
            listeners: Mutex::default(),
            end_listeners: Mutex::default(),
        }
    }

    pub(super) fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for every request and worker event received before.
    pub(super) async fn turn(self: &Arc<Self>) -> Turn {
        let place = Arc::clone(&self.turns).lock_owned().await;
        Turn {
            jobs: Arc::clone(self),
            _place: place,
        }
    }

    /// Does `work` in the next turn. Once begun it goes on to its end, also when the caller stops
    /// waiting (a browser that went away), so no job is lost half way.
    pub(super) async fn serial<T, F>(
        self: &Arc<Self>,
        work: impl FnOnce(Arc<Self>) -> F,
    ) -> Result<T, DomainError>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, DomainError>> + Send + 'static,
    {
        let turn = self.turn().await;
        turn.finish(work(Arc::clone(self))).await
    }

    pub(super) fn publish(&self, event: CoreEvent) {
        self.deps.events.publish(event);
    }

    /// Every new status goes through here, so those who wait for the end of a job hear of it.
    ///
    /// A queued job's update carries the hold while it lasts ("Waiting for application restart").
    pub(super) fn publish_job(&self, job: &Job) {
        if job.status.has_ended() {
            for listener in self.end_listeners().iter() {
                listener(job);
            }
        }
        let held_for_restart = self.state().holds(job);
        let job = Arc::new(job.clone());
        self.publish(CoreEvent::JobUpdated {
            job,
            held_for_restart,
        });
    }

    pub(super) fn publish_removed(&self, job: &Job) {
        self.publish(CoreEvent::JobRemoved {
            job_id: job.id.clone(),
            owner_id: job.owner_id.clone(),
        });
    }

    pub(super) fn publish_progress(&self, job: &Job) {
        self.publish(CoreEvent::JobProgress {
            job_id: job.id.clone(),
            owner_id: job.owner_id.clone(),
            progress: job.progress.clone(),
        });
    }

    pub(super) fn add_listener(&self, listener: RunningJobsListener) {
        self.listeners().all.push(listener);
    }

    pub(super) fn add_end_listener(&self, listener: JobEndListener) {
        self.end_listeners().push(listener);
    }

    fn end_listeners(&self) -> MutexGuard<'_, Vec<JobEndListener>> {
        self.end_listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn listeners(&self) -> MutexGuard<'_, Listeners> {
        self.listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Tells the listeners the number of running jobs when it changed.
    fn report(&self) {
        let count = self.state().running_jobs();
        let listeners = {
            let mut listeners = self.listeners();
            if listeners.last_count == count {
                return;
            }
            listeners.last_count = count;
            listeners.all.clone()
        };
        for listener in listeners {
            listener(count);
        }
    }
}

impl Turn {
    /// Does the rest of this turn in a task of its own.
    pub(super) async fn finish<T, F>(self, work: F) -> Result<T, DomainError>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, DomainError>> + Send + 'static,
    {
        let tasks = Arc::clone(&self.jobs.deps.tasks);
        let (answer, answered) = oneshot::channel();
        let task = async move {
            let result = work.await;
            drop(self);
            // Nobody waits any more when the caller went away.
            drop(answer.send(result));
        };
        tasks.spawn(task.boxed());
        answered.await.unwrap_or_else(|_| {
            let message = "The job coordinator could not finish the request";
            Err(DomainError::new(DomainErrorCode::IoError, message))
        })
    }
}
