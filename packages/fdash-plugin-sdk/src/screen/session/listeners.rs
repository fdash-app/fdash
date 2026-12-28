//! Whom the author wants to hear of what happens beside the elements.
use std::collections::HashMap;
use std::rc::Rc;

use super::Job;
use crate::screen::file::File;
use crate::screen::work::{Hears, Work};

/// What becomes of a plan that a task of the plugin proposed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanState {
    /// Its preview is open.
    Shown,
    /// It waits at its job until the user looks.
    Waiting,
    /// The user put the preview away.
    Closed,
    /// They agreed, and a job of its own runs it (`cx.on_job`).
    Started,
}

impl PlanState {
    pub(crate) fn told(name: &str) -> Option<Self> {
        Some(match name {
            "shown" => Self::Shown,
            "waiting" => Self::Waiting,
            "closed" => Self::Closed,
            "started" => Self::Started,
            _ => return None,
        })
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn tell(self) -> &'static str {
        match self {
            Self::Shown => "shown",
            Self::Waiting => "waiting",
            Self::Closed => "closed",
            Self::Started => "started",
        }
    }
}

pub(crate) type Once<S> = Box<dyn FnOnce(&mut S) -> Work<S>>;
type Leaves<S> = Box<dyn FnOnce(&mut S)>;
type OnChange<S> = Rc<dyn Fn(&mut S) -> Work<S>>;
type OnPlan<S> = Rc<dyn Fn(&mut S, String, PlanState) -> Work<S>>;

pub(crate) struct Listeners<S> {
    pub close: Vec<Leaves<S>>,
    pub files: Vec<Hears<S, Vec<File>>>,
    pub jobs: Vec<Hears<S, Job>>,
    pub plans: Vec<OnPlan<S>>,
    pub settings: Vec<OnChange<S>>,
    pub timers: HashMap<u64, Once<S>>,
    pub last_timer: u64,
    /// What happened before the state was there.
    pub early: Vec<Once<S>>,
}

impl<S> Default for Listeners<S> {
    fn default() -> Self {
        Self {
            close: vec![],
            files: vec![],
            jobs: vec![],
            plans: vec![],
            settings: vec![],
            timers: HashMap::new(),
            last_timer: 0,
            early: vec![],
        }
    }
}
