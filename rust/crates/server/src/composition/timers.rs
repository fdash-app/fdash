//! What the core does from time to time.

use std::sync::Arc;
use std::time::Duration;

use fdash_adapters::system::InProcessEventBus;
use fdash_application::RootsWatch;
use fdash_application::ports::{Drives, Logger, PluginRegistry as _};
use fdash_os::process::{keep_little_free_memory, return_free_memory};
use tokio::task::{JoinSet, spawn_blocking};
use tokio::time::{Instant, MissedTickBehavior, interval_at, sleep_until};

use super::core::Core;

/// How often maintenance runs (plan sweep, job pruning and unsaved changes nobody came back for, brief 10.3 and 10.4).
const MAINTENANCE_INTERVAL: Duration = Duration::from_mins(10);
/// Idle plugin hosts are stopped (brief 8.4); a sweep this often keeps the overshoot small.
const PLUGIN_HOST_SWEEP: Duration = Duration::from_secs(30);
/// Mounted archives nobody uses close after their grace period (brief 5.3); then their hosts may idle.
const MOUNT_SWEEP: Duration = Duration::from_secs(15);
/// Screens of plugins whose window is gone are closed (ADR-0050), those of a page that said so about 10 seconds later.
const SCREEN_SWEEP: Duration = Duration::from_secs(5);
/// Memory that is no longer used goes back to the system this often, so a server that listed one very large
/// folder does not stay large.
const MEMORY_RETURN: Duration = Duration::from_secs(10);

/// How often it is looked whether a disk came or went (ADR-0066).
const ROOTS_LOOK: Duration = Duration::from_secs(2);

/// Enabled WebAssembly plugins are compiled this long after the start, when the first requests are answered
/// (ADR-0042).
const PLUGIN_PREPARATION: Duration = Duration::from_secs(2);

/// Starts the timers, with another interval of the maintenance in some tests. They end when the answer is dropped.
pub(super) async fn start_timers(
    core: &Arc<Core>,
    maintenance: Option<Duration>,
    (drives, events): (Option<Arc<dyn Drives>>, &Arc<InProcessEventBus>),
    logger: &Arc<dyn Logger>,
) -> JoinSet<()> {
    let mut timers = JoinSet::new();
    // None where the storage is no disks.
    if let Some(drives) = drives {
        let watch = RootsWatch::new(drives, events.clone());
        let events = Arc::clone(events);
        // What is there at the start is nothing new.
        watch.look().await;
        let watch = Arc::new(watch);
        let first = Instant::now() + ROOTS_LOOK;
        timers.spawn(every(ROOTS_LOOK, first, Arc::clone(logger), move || {
            let (watch, events) = (Arc::clone(&watch), Arc::clone(&events));
            async move {
                // Only while somebody listens.
                if events.has_subscribers() {
                    watch.look().await;
                }
            }
        }));
    }
    let maintenance = maintenance.unwrap_or(MAINTENANCE_INTERVAL);
    let maintained = Arc::clone(core);
    // At startup as well.
    let start = Instant::now();
    timers.spawn(every(maintenance, start, Arc::clone(logger), move || {
        let core = Arc::clone(&maintained);
        async move {
            let _ = core.maintenance.run().await;
        }
    }));
    // Not at startup: a client has to come back first and say which changes it shows, however old they are.
    let changed_files = core.changed_files.clone();
    timers.spawn(every(
        maintenance,
        start + maintenance,
        Arc::clone(logger),
        move || {
            let files = changed_files.clone();
            async move {
                let _ = files.expire_unused().await;
            }
        },
    ));
    let hosts = core.plugin_hosts.clone();
    timers.spawn(every(
        PLUGIN_HOST_SWEEP,
        start + PLUGIN_HOST_SWEEP,
        Arc::clone(logger),
        move || {
            let hosts = hosts.clone();
            async move { hosts.sweep_idle().await }
        },
    ));
    let mounts = core.mounts.clone();
    timers.spawn(every(
        MOUNT_SWEEP,
        start + MOUNT_SWEEP,
        Arc::clone(logger),
        move || {
            let mounts = mounts.clone();
            async move { drop(mounts.sweep().await) }
        },
    ));
    let screens = core.screens.clone();
    timers.spawn(every(
        SCREEN_SWEEP,
        start + SCREEN_SWEEP,
        Arc::clone(logger),
        move || {
            let screens = screens.clone();
            async move { screens.sweep() }
        },
    ));
    let prepared = Arc::clone(core);
    timers.spawn(async move {
        sleep_until(start + PLUGIN_PREPARATION).await;
        let plugins = prepared.plugins.list().await.unwrap_or_default();
        let enabled = plugins.iter().filter(|view| view.plugin.is_active());
        let ids: Vec<_> = enabled.map(|view| view.plugin.id.to_string()).collect();
        prepared.plugin_hosts.prepare(&ids).await;
    });
    keep_little_free_memory();
    timers.spawn(every(
        MEMORY_RETURN,
        start + MEMORY_RETURN,
        Arc::clone(logger),
        || async {
            // Not on a thread that serves requests: it blocks.
            let _returned = spawn_blocking(return_free_memory).await;
        },
    ));
    timers
}

/// Runs `work` at `first` and then every `period`. A run never overlaps the one before; one that panics
/// is logged and the next runs as planned.
async fn every<W: Future<Output = ()> + Send + 'static>(
    period: Duration,
    first: Instant,
    logger: Arc<dyn Logger>,
    work: impl Fn() -> W,
) {
    let mut ticks = interval_at(first, period);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        ticks.tick().await;
        if let Err(error) = tokio::spawn(work()).await {
            logger.error(
                "Periodic work failed",
                [("error", error.to_string().into())],
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use fdash_application::testing::RecordingLogger;
    use tokio::time::{Instant, sleep};

    use super::every;

    const PERIOD: Duration = Duration::from_secs(10);

    /// Runs `work`, which gets the number of its run, for `seconds` of paused time from now on, and
    /// answers how often it ran.
    async fn runs_within<W: Future<Output = ()> + Send + 'static>(
        seconds: u64,
        logger: &Arc<RecordingLogger>,
        work: impl Fn(usize) -> W + Send + 'static,
    ) -> usize {
        let runs = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&runs);
        let timer = every(PERIOD, Instant::now(), logger.clone(), move || {
            work(counted.fetch_add(1, Ordering::SeqCst))
        });
        tokio::select! {
            () = timer => unreachable!("a timer has no end"),
            () = sleep(Duration::from_secs(seconds)) => runs.load(Ordering::SeqCst),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn runs_at_once_and_after_every_period() {
        let logger = Arc::new(RecordingLogger::default());
        assert_eq!(runs_within(25, &logger, |_| async {}).await, 3);
    }

    #[tokio::test(start_paused = true)]
    async fn never_runs_beside_a_run_that_takes_longer() {
        let logger = Arc::new(RecordingLogger::default());
        let slow = |_| sleep(Duration::from_secs(100));
        assert_eq!(runs_within(95, &logger, slow).await, 1);
    }

    #[tokio::test(start_paused = true)]
    async fn goes_on_after_a_run_that_failed() {
        let logger = Arc::new(RecordingLogger::default());
        let runs = runs_within(25, &logger, |run| async move {
            assert_ne!(run, 0, "the first run fails");
        });
        assert_eq!(runs.await, 3);
        let records = logger.records.all();
        let messages: Vec<_> = records.iter().map(|record| &*record.message).collect();
        assert_eq!(messages, ["Periodic work failed"]);
    }
}
