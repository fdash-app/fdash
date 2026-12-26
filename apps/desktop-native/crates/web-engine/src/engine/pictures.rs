//! The memory in which the app gets the pictures of the page.

use fdash_web_engine::{FromEngine, Memory, Sender};

/// One that is shown, one that the compositor may still read, one to write.
const PARTS: usize = 3;

struct Pool {
    memory: Memory,
    width: u32,
    height: u32,
    stride: u32,
    is_used: [bool; PARTS],
}

pub struct Pictures {
    sender: Sender,
    pool: Option<Pool>,
    copied: (u32, std::time::Duration),
}

impl Pictures {
    pub fn new(sender: Sender) -> Self {
        Self {
            sender,
            pool: None,
            copied: Default::default(),
        }
    }

    pub fn tell(&self, message: &FromEngine) {
        // When the app is gone, the reading thread ends this process.
        let _ = self.sender.send_from_engine(message, None);
    }

    /// Copies a picture for the app, whose rows are `stride` bytes long. WebKit's own shared memory has no descriptor
    /// that could be passed on.
    #[expect(clippy::print_stderr, reason = "what the trial finds out")]
    pub fn take(
        &mut self,
        (width, height, stride): (u32, u32, u32),
        data: &[u8],
        damage: Vec<[u32; 4]>,
    ) {
        let is_same =
            |pool: &Pool| (pool.width, pool.height, pool.stride) == (width, height, stride);
        if !self.pool.as_ref().is_some_and(is_same) {
            self.pool = self.make(width, height, stride);
        }
        let start = std::time::Instant::now();
        let Some(pool) = &mut self.pool else {
            return;
        };
        let length = stride as usize * height as usize;
        // More pictures than parts cannot be: the next one is drawn when the last one was shown.
        let slot = pool
            .is_used
            .iter()
            .position(|is_used| !is_used)
            .unwrap_or(0);
        let place = pool
            .memory
            .bytes_mut()
            .get_mut(slot * length..(slot + 1) * length);
        if let (Some(place), Some(data)) = (place, data.get(..length)) {
            place.copy_from_slice(data);
        }
        if let Some(is_used) = pool.is_used.get_mut(slot) {
            *is_used = true;
        }
        self.copied.0 += 1;
        self.copied.1 += start.elapsed();
        if self.copied.0 == 100 {
            eprintln!("copying {width} x {height}: {:?} each", self.copied.1 / 100);
            self.copied = Default::default();
        }
        self.tell(&FromEngine::Picture((
            u32::try_from(slot).unwrap_or(0),
            damage,
        )));
    }

    fn make(&self, width: u32, height: u32, stride: u32) -> Option<Pool> {
        let memory = Memory::new(stride as usize * height as usize * PARTS).ok()?;
        let sizes = FromEngine::Memory((width, height, stride, PARTS as u32));
        self.sender
            .send_from_engine(&sizes, Some(memory.fd()))
            .ok()?;
        Some(Pool {
            memory,
            width,
            height,
            stride,
            is_used: [false; PARTS],
        })
    }

    pub fn free(&mut self, slot: u32) {
        let used = self
            .pool
            .as_mut()
            .and_then(|pool| pool.is_used.get_mut(slot as usize));
        if let Some(is_used) = used {
            *is_used = false;
        }
    }
}
