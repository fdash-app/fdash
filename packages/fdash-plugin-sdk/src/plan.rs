//! A plan as a command, a task or a screen's task hands it to fdash, and what may become of it.

use crate::commands::Action;
use crate::tasks::TaskResult;
use crate::types::Plan;

/// Hands a plan to fdash, the same way for a command (`Ok(submit_plan(plan).into())` as its `Action`) and a task (as
/// its `TaskResult`). fdash shows its preview and runs it when the user confirms.
pub fn submit_plan(plan: Plan) -> SubmittedPlan {
    SubmittedPlan(plan)
}

/// A plan on its way to fdash, made by [`submit_plan`].
#[derive(Debug, Clone)]
#[must_use = "return it from the command or the task"]
pub struct SubmittedPlan(Plan);

impl SubmittedPlan {
    /// Runs the plan at once, without the preview. The manifest asks for it with `permissions.changes: "direct"`, and
    /// the user may take it back; the preview is shown then, and nothing tells the plugin. It is also shown for a plan
    /// that deletes, that overwrites without a question, or that changes a file with several hard links.
    pub fn directly(mut self) -> Self {
        self.0.direct = Some(true);
        self
    }
}

/// For a task that brings a report besides: `TaskResult { plan: Some(submit_plan(plan).directly().into()), report }`.
impl From<SubmittedPlan> for Plan {
    fn from(submitted: SubmittedPlan) -> Self {
        submitted.0
    }
}

impl From<SubmittedPlan> for Action {
    fn from(submitted: SubmittedPlan) -> Self {
        Self::SubmitPlan(submitted.0)
    }
}

impl From<SubmittedPlan> for TaskResult {
    fn from(submitted: SubmittedPlan) -> Self {
        Self {
            plan: Some(submitted.0),
            report: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, Plan, TaskResult, submit_plan};
    use crate::types::ConflictPolicy;

    fn plan() -> Plan {
        Plan {
            title: "Save".to_owned(),
            operations: Vec::new(),
            conflict_policy: ConflictPolicy::Ask,
            direct: None,
            shows: None,
        }
    }

    #[test]
    fn a_plan_runs_directly_only_when_the_plugin_says_so_for_a_command_and_a_task_alike() {
        let of_command = |action: Action| match action {
            Action::SubmitPlan(plan) => plan.direct,
            _ => panic!("no plan"),
        };
        assert_eq!(of_command(submit_plan(plan()).into()), None);
        let direct = submit_plan(plan()).directly();
        assert_eq!(of_command(direct.clone().into()), Some(true));
        let of_task = TaskResult::from(direct);
        assert_eq!(of_task.plan.and_then(|plan| plan.direct), Some(true));
        assert!(of_task.report.is_none());
    }
}
