//! What happens between a use case's look at a draft and its change.

use std::fmt;
use std::sync::Arc;

use async_trait::async_trait;
use fdash_application::jobs::JobCoordinator;
use fdash_application::ports::{Clock as _, JobRepository as _, JobScheduler};
use fdash_application::testing::test_path;
use fdash_application::{JobAnswer, JobView};
use fdash_domain::{
    ClipboardMode, ConflictPolicy, DomainError, DomainErrorCode, Job, JobId, JobStatus, Plan,
};
use futures_util::FutureExt as _;
use futures_util::future::BoxFuture;

use super::drafts::{create, roots};
use super::support::{Setup, code};

type Before = Box<dyn Fn(JobId) -> BoxFuture<'static, ()> + Send + Sync>;

/// The coordinator, with `before` run right before a draft is consumed.
struct Interrupted {
    jobs: Arc<JobCoordinator>,
    before: Before,
}

impl fmt::Debug for Interrupted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Interrupted")
    }
}

#[async_trait]
impl JobScheduler for Interrupted {
    async fn submit(&self, job: Job) -> Result<Job, DomainError> {
        self.jobs.submit(job).await
    }

    async fn create_draft(&self, job: Job) -> Result<Job, DomainError> {
        self.jobs.create_draft(job).await
    }

    async fn consume_draft(&self, id: &JobId, plan: Arc<Plan>) -> Result<Job, DomainError> {
        (self.before)(id.clone()).await;
        self.jobs.consume_draft(id, plan).await
    }

    async fn resume(&self, id: &JobId) -> Result<Job, DomainError> {
        self.jobs.resume(id).await
    }

    async fn retry(&self, failed_id: &JobId, retry: Job) -> Result<Job, DomainError> {
        self.jobs.retry(failed_id, retry).await
    }

    async fn discard(&self, id: &JobId) -> Result<(), DomainError> {
        self.jobs.discard(id).await
    }

    async fn expire_drafts(&self, created_before: i64) -> Result<usize, DomainError> {
        self.jobs.expire_drafts(created_before).await
    }

    async fn tell_why_jobs_wait(&self) {
        self.jobs.tell_why_jobs_wait().await;
    }

    async fn cancel(&self, id: &JobId) -> Result<(), DomainError> {
        self.jobs.cancel(id).await
    }

    async fn answer(&self, id: &JobId, answer: JobAnswer) -> Result<(), DomainError> {
        self.jobs.answer(id, answer).await
    }

    fn live(&self, id: &JobId) -> Option<JobView> {
        self.jobs.live(id)
    }
}

#[test]
fn a_paste_on_its_way_never_brings_an_expired_draft_back() {
    let test = Setup::with(roots, |core, deps| {
        // The request has loaded and checked its draft when the expiry runs; its change reaches the
        // scheduler right after it.
        let (jobs, clock) = (Arc::clone(&core.coordinator), Arc::clone(&core.clock));
        let before = move |_| {
            let (jobs, now) = (Arc::clone(&jobs), clock.now());
            async move { assert!(jobs.expire_drafts(now - 5).await.is_ok()) }.boxed()
        };
        deps.scheduler = Arc::new(Interrupted {
            jobs: Arc::clone(&core.coordinator),
            before: Box::new(before),
        });
    });
    let cut = create(&test, ClipboardMode::Cut, &["/media/docs/b.txt"])
        .unwrap()
        .id;
    test.core.clock.advance(10);
    let two = test_path("/media/two");
    let paste = &test.use_cases.paste_draft;
    let pasted = test.run(paste.execute(&test.owner, &cut, &two, ConflictPolicy::Skip));
    assert_eq!(code(pasted), DomainErrorCode::NotFound);
    assert_eq!(test.stored_ids().len(), 0);
    assert_eq!(test.removed(), [(cut, test.owner.id.clone())]);
}

#[test]
fn a_paste_that_a_new_copy_overtakes_starts_nothing() {
    let test = Setup::with(roots, |core, deps| {
        // Another copy lands between this paste's look at the draft and its start.
        let jobs = Arc::clone(&core.coordinator);
        let store = Arc::clone(&core.jobs);
        let before = move |id| {
            let (jobs, store) = (Arc::clone(&jobs), Arc::clone(&store));
            async move {
                let mut next: Job = store.get(&id).await.unwrap();
                next.id = JobId::parse("newer").unwrap();
                assert!(jobs.create_draft(next).await.is_ok());
            }
            .boxed()
        };
        deps.scheduler = Arc::new(Interrupted {
            jobs: Arc::clone(&core.coordinator),
            before: Box::new(before),
        });
    });
    let cut = create(&test, ClipboardMode::Cut, &["/media/docs/b.txt"])
        .unwrap()
        .id;
    let two = test_path("/media/two");
    let paste = &test.use_cases.paste_draft;
    let pasted = test.run(paste.execute(&test.owner, &cut, &two, ConflictPolicy::Skip));
    assert_eq!(code(pasted), DomainErrorCode::NotFound);
    assert_eq!(test.started(), []);
    assert_eq!(test.stored_ids(), ["newer"]);
    let newer = JobId::parse("newer").unwrap();
    assert_eq!(test.status(&newer), JobStatus::Draft);
}
