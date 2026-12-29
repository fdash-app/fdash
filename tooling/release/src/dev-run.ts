/**
 * The run of CI on `dev` that made what a push to `main` publishes (owner decision 2026-12-29, docs/releasing.md). It is found by the
 * commit, and its files only by the number of the run.
 */

/** A run as the API of GitHub lists it, as far as it is read here. */
export interface ListedRun {
  readonly id: number;
  readonly run_number: number;
  readonly head_sha: string;
  readonly head_branch: string | null;
  readonly head_repository: { readonly full_name: string } | null;
  readonly event: string;
  readonly status: string;
  readonly html_url: string;
}
/** A job of the last attempt of a run. */
export interface ListedJob {
  readonly name: string;
  readonly status: string;
  readonly conclusion: string | null;
}
export interface ListedArtifact {
  readonly name: string;
  readonly expired: boolean;
}

/** The path that lists the runs for a commit, below the address of the repository in the API. */
export const runsPath = (commit: string): string =>
  `actions/workflows/ci.yml/runs?${new URLSearchParams({ head_sha: commit, branch: "dev", event: "push", per_page: "100" }).toString()}`;

/**
 * The newest run that a push to `dev` of this repository started for exactly this commit. Every field is compared again: a
 * pull request may come from a branch called `dev`, and runs of other branches leave out what passed before.
 */
export function runOfDev(
  runs: readonly ListedRun[],
  commit: string,
  repository: string,
): ListedRun | undefined {
  return runs
    .filter(
      (run) =>
        run.head_sha === commit &&
        run.head_branch === "dev" &&
        run.event === "push" &&
        run.head_repository?.full_name === repository,
    )
    .toSorted((a, b) => b.run_number - a.run_number)[0];
}

/** The job at the end of `ci.yml` that says whether everything passed. */
const VERDICT = "CI";

/**
 * Whether the run passed. Its verdict counts and not the whole run, which goes on with the packages. Throws when it did not: then
 * there is nothing to wait for.
 */
export function runState(run: ListedRun, jobs: readonly ListedJob[]): "passed" | "running" {
  const verdict = jobs.find(({ name }) => name === VERDICT);
  if (verdict?.status === "completed" && verdict.conclusion === "success") return "passed";
  if (verdict?.status !== "completed" && run.status !== "completed") return "running";
  throw new Error(
    `CI on dev did not pass for this commit (${verdict?.conclusion ?? "no verdict"}): ${run.html_url}. After a hiccup choose "Re-run failed jobs" there and then here; otherwise mend it on dev and move main to the new commit.`,
  );
}

/**
 * Whether the run has what is to be published. It appears there after the verdict, each package once it is checked. Throws when
 * there is nothing to wait for.
 */
export function filesState(
  run: ListedRun,
  needed: readonly string[],
  listed: readonly ListedArtifact[],
): "there" | "running" {
  const expired = needed.filter((name) => listed.some((each) => each.name === name && each.expired));
  if (expired.length > 0)
    throw new Error(
      `GitHub has deleted ${expired.join(", ")} after 90 days. Choose "Re-run all jobs" in ${run.html_url}, or when that is too old push any commit to dev; then move main to it.`,
    );
  const missing = needed.filter((name) => !listed.some((each) => each.name === name));
  if (missing.length === 0) return "there";
  if (run.status !== "completed") return "running";
  throw new Error(
    `${run.html_url} did not make ${missing.join(", ")}: choose "Re-run failed jobs" there and then here, or mend it on dev and move main to the new commit.`,
  );
}
