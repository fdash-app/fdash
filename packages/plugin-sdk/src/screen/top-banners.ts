import type { TopBanner } from "./description.ts";
import type { HandlerRuns } from "./handler-runs.ts";

/** What stands above everything. `problem`: why something is not kept, which the user cannot put away. */
export function topBanners(problem: string | undefined, runs: HandlerRuns): readonly TopBanner[] {
  const { failure } = runs;
  return [
    ...(problem === undefined ? [] : [{ id: "problem" as const, text: problem }]),
    ...(failure === undefined
      ? []
      : [{ id: "failure" as const, text: failure, onClose: () => runs.forgetFailure() }]),
  ];
}
