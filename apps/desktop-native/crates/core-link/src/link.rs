//! The link to a running core.

mod window;
mod worker;

use std::io::Read;
use std::process::Child;
use std::sync::mpsc::{Sender, channel};
use std::thread::{self, JoinHandle};

use fdash_app_model::{CoreCall, CoreFailure, Event};
use fdash_contracts::{DesktopLinkClientMessage, DesktopLinkClientMessageStart, Json};

use crate::direct::{FileAnswer, FileRequest, RouteRequest};
use crate::process::{CoreSetup, Started, start};
use worker::{Work, Worker};

/// A running core. Dropped, it tells the core to end and waits for it.
pub struct CoreLink {
    work: Sender<Work>,
    threads: Vec<JoinHandle<()>>,
    core: Child,
}

impl std::fmt::Debug for CoreLink {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CoreLink")
            .field("core", &self.core.id())
            .finish_non_exhaustive()
    }
}

impl CoreLink {
    /// Starts a core. `on_event` hears of it on a thread of the link.
    pub fn start(
        setup: &CoreSetup,
        on_event: impl FnMut(Event) + Send + 'static,
    ) -> Result<Self, String> {
        let Started {
            core,
            input,
            output,
        } = start(setup)?;
        let (work, waiting) = channel();
        let first = DesktopLinkClientMessage::Start(DesktopLinkClientMessageStart {
            state_dir: setup.state_dir.display().to_string().into(),
            app_dir: setup.app_dir.display().to_string().into(),
            home_dir: setup.home_dir.display().to_string().into(),
            node: setup.node.as_str().into(),
            version: setup.version.as_str().into(),
        });
        let received = work.clone();
        let reader = thread::spawn(move || read(output, &received));
        let worker = thread::spawn(move || {
            let mut worker = Worker::new(input, on_event);
            let ended = worker
                .writer
                .message(&first)
                .and_then(|()| waiting.iter().try_for_each(|work| worker.take(work)));
            if let Err(message) = ended {
                worker.tell(Event::Disconnected { message });
            }
        });
        Ok(Self {
            work,
            threads: vec![worker, reader],
            core,
        })
    }

    pub fn call(&self, call: u64, key: String, request: CoreCall) {
        // Without the core nobody waits for the answer any more: `Disconnected` told so.
        let _ = self.work.send(Work::Call { call, key, request });
    }

    /// Nobody waits for the answer to that call any more; the core stops working on it.
    pub fn cancel(&self, call: u64) {
        let _ = self.work.send(Work::Cancel(call));
    }

    /// Asks a JSON route past the model. `done` hears the answer on a thread of the link, or is dropped with it.
    pub fn ask(
        &self,
        request: RouteRequest,
        done: impl FnOnce(Result<Json, CoreFailure>) + Send + 'static,
    ) {
        let _ = self.work.send(Work::Ask(request, Box::new(done)));
    }

    /// Loads a file of the `fdash:` scheme as a whole, as [`Self::ask`] does.
    pub fn fetch(
        &self,
        request: FileRequest,
        done: impl FnOnce(Result<FileAnswer, String>) + Send + 'static,
    ) {
        let _ = self.work.send(Work::Fetch(request, Box::new(done)));
    }

    pub fn process_id(&self) -> u32 {
        self.core.id()
    }
}

impl Drop for CoreLink {
    fn drop(&mut self) {
        let _ = self.work.send(Work::Close);
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
        let _ = self.core.wait();
    }
}

fn read(mut output: Box<dyn Read + Send>, work: &Sender<Work>) {
    let mut buffer = vec![0; 256 * 1024];
    while let Ok(count) = output.read(&mut buffer)
        && count > 0
    {
        let bytes = buffer.get(..count).unwrap_or_default().to_vec();
        if work.send(Work::Received(bytes)).is_err() {
            return;
        }
    }
    let _ = work.send(Work::Ended);
}
