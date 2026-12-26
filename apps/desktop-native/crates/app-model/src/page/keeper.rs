//! Which pages stay loaded (web-core's `keepFrames`): those of the shown tabs, and of the tabs behind them up to a limit.

/// What a page is for: another page in the same tab (another viewer, another file opened) is a new one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageKey {
    pub tab: String,
    pub page: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveFrame {
    /// Never used twice; a page loaded again has a new one.
    pub id: u64,
    pub key: PageKey,
    pub is_visible: bool,
    /// The turn it was visible in last: of the hidden ones the smallest goes first.
    last_shown: u64,
}

#[derive(Debug, Clone)]
pub struct Keeper {
    /// In the order they were made.
    frames: Vec<LiveFrame>,
    turn: u64,
    next_id: u64,
    hidden: usize,
}

impl Keeper {
    /// `hidden` pages stay loaded behind the shown ones.
    pub fn new(hidden: usize) -> Self {
        Self {
            frames: Vec::new(),
            turn: 0,
            next_id: 1,
            hidden,
        }
    }

    pub fn frames(&self) -> &[LiveFrame] {
        &self.frames
    }

    /// The page of a tab is loaded again.
    pub fn retry(&mut self, tab: &str) {
        let Some(at) = self.frames.iter().position(|frame| frame.key.tab == tab) else {
            return;
        };
        self.turn += 1;
        let old = self.frames.remove(at);
        let id = self.take_id();
        self.frames.push(LiveFrame { id, ..old });
    }

    /// The tabs with a page changed: those on the screen, and all that are open.
    pub fn tabs(&mut self, shown: &[PageKey], open: &[PageKey]) {
        self.turn += 1;
        let turn = self.turn;
        self.frames
            .retain(|frame| shown.contains(&frame.key) || open.contains(&frame.key));
        for frame in &mut self.frames {
            frame.is_visible = shown.contains(&frame.key);
            if frame.is_visible {
                frame.last_shown = turn;
            }
        }
        let mut hidden: Vec<(u64, u64)> = self
            .frames
            .iter()
            .filter(|frame| !frame.is_visible)
            .map(|frame| (frame.last_shown, frame.id))
            .collect();
        hidden.sort_by_key(|(last_shown, _)| std::cmp::Reverse(*last_shown));
        let dropped: Vec<u64> = hidden.iter().skip(self.hidden).map(|(_, id)| *id).collect();
        self.frames.retain(|frame| !dropped.contains(&frame.id));
        for key in shown {
            if self.frames.iter().any(|frame| frame.key == *key) {
                continue;
            }
            let id = self.take_id();
            self.frames.push(LiveFrame {
                id,
                key: key.clone(),
                is_visible: true,
                last_shown: turn,
            });
        }
    }

    fn take_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
}
