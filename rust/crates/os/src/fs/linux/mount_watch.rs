//! Being told by Linux that something was mounted or unmounted (ADR-0066): a thread that waits in `poll` on
//! `/proc/self/mountinfo`, without a timeout.

use std::io;
use std::os::fd::OwnedFd;
use std::thread::{self, JoinHandle};

use rustix::event::{EventfdFlags, PollFd, PollFlags, eventfd, poll};
use rustix::fs::{Mode, OFlags, SeekFrom, open, seek};
use rustix::io::{Errno, read, write};

/// A thread that waits for changes of the mounts; it ends when this is dropped.
#[derive(Debug)]
pub struct MountWatch {
    /// Written to once, to wake the thread for its end.
    end: OwnedFd,
    thread: Option<JoinHandle<()>>,
}

/// Calls `told` whenever the mounts changed since this call.
pub fn watch_mounts(told: impl Fn() + Send + 'static) -> io::Result<MountWatch> {
    // The kernel reports what changed since the file was opened.
    let mounts = open(
        "/proc/self/mountinfo",
        OFlags::RDONLY | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let end = eventfd(0, EventfdFlags::CLOEXEC)?;
    let woken = end.try_clone()?;
    let thread = thread::Builder::new()
        .name("fdash-mounts".to_owned())
        .spawn(move || wait(&mounts, &woken, &told))?;
    Ok(MountWatch {
        end,
        thread: Some(thread),
    })
}

fn wait(mounts: &OwnedFd, end: &OwnedFd, told: &impl Fn()) {
    loop {
        let mut waited = [
            PollFd::new(mounts, PollFlags::PRI),
            PollFd::new(end, PollFlags::IN),
        ];
        match poll(&mut waited, None) {
            Ok(_) => {}
            Err(Errno::INTR) => continue,
            Err(_) => return,
        }
        let [of_mounts, of_end] = waited.map(|one| one.revents());
        // A change is `PRI` with `ERR`. Anything else would come again at once, so the watch ends.
        if !of_end.is_empty() || !of_mounts.contains(PollFlags::PRI) {
            return;
        }
        read_again(mounts);
        told();
    }
}

fn read_again(mounts: &OwnedFd) {
    if seek(mounts, SeekFrom::Start(0)).is_err() {
        return;
    }
    let mut buffer = [0_u8; 4096];
    while read(mounts, &mut buffer).is_ok_and(|length| length > 0) {}
}

impl Drop for MountWatch {
    fn drop(&mut self) {
        // Without the word the thread would wait for ever, so it is not waited for then.
        if write(&self.end, &1_u64.to_ne_bytes()).is_ok()
            && let Some(thread) = self.thread.take()
        {
            let _ended = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::watch_mounts;

    /// The processor time of the thread of this name, in ticks of the system.
    #[expect(
        clippy::disallowed_methods,
        reason = "the test looks at its own process"
    )]
    fn ticks_of(name: &str) -> Option<u64> {
        let tasks = std::fs::read_dir("/proc/self/task").ok()?;
        tasks.flatten().find_map(|task| {
            let stat = std::fs::read_to_string(task.path().join("stat")).ok()?;
            let (start, rest) = stat.rsplit_once(") ")?;
            start.ends_with(name).then_some(())?;
            // The 14th and 15th field of the file: the time in the program and in the system.
            let mut fields = rest.split(' ').skip(11);
            let of_program: u64 = fields.next()?.parse().ok()?;
            let of_system: u64 = fields.next()?.parse().ok()?;
            Some(of_program + of_system)
        })
    }

    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "only real time shows that a thread does nothing"
    )]
    fn waits_without_the_processor_and_ends_at_once() {
        let watch = watch_mounts(|| ()).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        // A loop that does not wait would have taken about 30.
        assert!(ticks_of("fdash-mounts").unwrap() < 5);
        // Returns only once the thread has ended, so a thread that did not wake would hang the test.
        drop(watch);
    }
}
