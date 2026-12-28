//! Whom the author wants to hear of what happens beside the elements.
use std::any::Any;
use std::rc::Rc;

use super::Job;
use crate::screen::file::File;
use crate::screen::work::{AnyWork, Hears, Once};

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

type Leaves = Box<dyn FnOnce(&mut dyn Any)>;
type OnChange = Rc<dyn Fn(&mut dyn Any) -> AnyWork>;
type OnPlan = Rc<dyn Fn(&mut dyn Any, String, PlanState) -> AnyWork>;

#[derive(Default)]
pub(crate) struct Listeners {
    pub close: Vec<Leaves>,
    pub files: Vec<Hears<Vec<File>>>,
    pub jobs: Vec<Hears<Job>>,
    pub plans: Vec<OnPlan>,
    pub settings: Vec<OnChange>,
    pub timers: Vec<(u64, Once)>,
    pub last_timer: u64,
    /// What happened before the state was there.
    pub early: Vec<Once>,
}

impl Listeners {
    pub fn take_timer(&mut self, number: u64) -> Option<Once> {
        let at = self.timers.iter().position(|(own, _)| *own == number)?;
        Some(self.timers.remove(at).1)
    }
}
