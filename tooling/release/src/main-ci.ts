/**
 * Whether the CI of `main` passed for a commit. A release is published only then (docs/releasing.md): on `main` everything
 * runs and is built from nothing, and nothing else proves the same.
 */

/** A run of a workflow as the API of GitHub lists it, in the state of its last attempt. */
export interface WorkflowRun {
  readonly number: number;
  readonly commit: string;
  readonly branch: string;
  readonly event: string;
  readonly status: string;
  /** Null until the run has ended, also while it is repeated. */
  readonly conclusion: string | null;
  readonly url: string;
}

/** The path below the repository's address in the API that lists the runs for `commit`. */
export const mainCiPath = (commit: string): string =>
  `/actions/workflows/ci.yml/runs?${new URLSearchParams({ head_sha: commit, branch: "main", event: "push", per_page: "100" })}`;

function parseRun(run: unknown): WorkflowRun {
  if (typeof run !== "object" || run === null) throw new Error("A run is no object");
  const fields = new Map<string, unknown>(Object.entries(run));
  const text = (name: string): string => {
    const value = fields.get(name);
    if (typeof value !== "string") throw new Error(`A run has no ${name}`);
    return value;
  };
  const number = fields.get("run_number");
  if (typeof number !== "number") throw new Error("A run has no run_number");
  return {
    number,
    commit: text("head_sha"),
    branch: text("head_branch"),
    event: text("event"),
    status: text("status"),
    conclusion: fields.get("conclusion") === null ? null : text("conclusion"),
    url: text("html_url"),
  };
}

/** Reads an answer of the API; throws when it is not one. */
export function parseRuns(answer: unknown): readonly WorkflowRun[] {
  if (typeof answer !== "object" || answer === null || !("workflow_runs" in answer))
    throw new Error("The answer lists no runs");
  if (!Array.isArray(answer.workflow_runs)) throw new Error("The answer lists no runs");
  return answer.workflow_runs.map(parseRun);
}

const AGAIN = 'then choose "Re-run failed jobs" in this run';

/**
 * Why `commit` may not be published, undefined when it may. Only a push to `main` counts: the run of `dev` leaves out what
 * passed before, and a pull request may come from a branch called `main`. Of several runs the newest one decides.
 */
export function mainCiProblem(commit: string, runs: readonly WorkflowRun[]): string | undefined {
  const [run] = runs
    .filter((each) => each.commit === commit && each.branch === "main" && each.event === "push")
    .sort((a, b) => b.number - a.number);
  if (run === undefined)
    return `CI has not run on main for ${commit}. Move main to this commit, wait until its CI is green, ${AGAIN}.`;
  if (run.status !== "completed")
    return `CI of main is not finished for ${commit} (${run.status}): ${run.url}. Wait until it is green, ${AGAIN}.`;
  if (run.conclusion === "success") return undefined;
  return `CI of main did not pass for ${commit} (${run.conclusion ?? "no result"}): ${run.url}. If its failed jobs pass when they run again, ${AGAIN}. Otherwise this commit is not released.`;
}
