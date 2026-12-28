import type { ScreenMessage } from "@fdash-app/contracts";
import type { HandlerRuns } from "./handler-runs.ts";
import type { Handled } from "./part.ts";
import type { PlanState, ScreenItem } from "./screen.ts";
import { itemOf } from "./screen-context.ts";

/** What the author's code wants to hear besides the elements. */
export class Listeners {
  readonly close: (() => void)[] = [];
  readonly dropped: ((files: readonly ScreenItem[]) => Handled)[] = [];
  readonly plan: ((planId: string, state: PlanState) => Handled)[] = [];
  readonly settings: (() => Handled)[] = [];

  heard(message: Extract<ScreenMessage, { type: "files" | "plan" | "settings" }>, runs: HandlerRuns): void {
    if (message.type === "files")
      for (const listener of this.dropped) runs.run(() => listener(message.files.map(itemOf)));
    else if (message.type === "plan")
      for (const listener of this.plan) runs.runAside(() => listener(message.planId, message.state));
    else for (const listener of this.settings) runs.runAside(listener);
  }
}
