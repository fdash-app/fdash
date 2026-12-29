import type { pluginRuntime } from "@fdash-app/contracts";

/**
 * A plan on its way to fdash, made by `actions.submitPlan`: the action of a command, and what a task may return. fdash
 * shows its preview, unless it runs {@link directly}.
 */
export class SubmittedPlan {
  readonly tag = "submitPlan";
  readonly val: pluginRuntime.Plan;

  constructor(plan: pluginRuntime.Plan) {
    this.val = plan;
  }

  /**
   * Runs the plan at once, without the preview. The manifest asks for it with `permissions.changes: "direct"`, and the
   * user may take it back; the preview is shown then, and nothing tells the plugin. It is also shown for a plan that
   * deletes, that overwrites without a question, or that changes a file with several hard links.
   */
  directly(): SubmittedPlan {
    return new SubmittedPlan({ ...this.val, direct: true });
  }
}
