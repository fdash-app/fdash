import { describe, expect, it } from "vitest";
import { filesState, type ListedJob, type ListedRun, runOfDev, runState, runsPath } from "./dev-run.ts";
import { packagesOf } from "./packages.ts";

const COMMIT = "2270cfdbb";
const REPOSITORY = "fdash-app/fdash";
const run = (changes: Partial<ListedRun> = {}): ListedRun => ({
  id: 70,
  run_number: 7,
  head_sha: COMMIT,
  head_branch: "dev",
  head_repository: { full_name: REPOSITORY },
  event: "push",
  status: "completed",
  html_url: "https://github.com/fdash-app/fdash/actions/runs/70",
  ...changes,
});
const found = (...runs: ListedRun[]) => runOfDev(runs, COMMIT, REPOSITORY)?.id;

describe("the run of dev for the commit that main moved to", () => {
  it("is asked for by the commit, the branch and the event", () => {
    expect(runsPath(COMMIT)).toBe(
      `actions/workflows/ci.yml/runs?head_sha=${COMMIT}&branch=dev&event=push&per_page=100`,
    );
  });

  it("is the newest one, in whatever order they come", () => {
    const newer = run({ id: 80, run_number: 8 });
    expect(found(run(), newer)).toBe(80);
    expect(found(newer, run())).toBe(80);
    expect(found()).toBeUndefined();
  });

  it.each<[string, Partial<ListedRun>]>([
    ["another commit", { head_sha: "cde72eee5" }],
    ["another branch", { head_branch: "ci/next" }],
    ["a pull request from a branch called dev", { event: "pull_request" }],
    ["a start by hand", { event: "workflow_dispatch" }],
    ["a fork", { head_repository: { full_name: "somebody/fdash" } }],
    ["a deleted fork", { head_repository: null }],
  ])("is never that of %s", (_, changes) => {
    expect(found(run({ run_number: 9, ...changes }))).toBeUndefined();
  });
});

describe("the state of the run", () => {
  const verdict = (status: string, conclusion: string | null = null): ListedJob[] => [
    { name: "Plan", status: "completed", conclusion: "success" },
    { name: "CI", status, conclusion },
  ];

  it("is passed with its verdict, whatever becomes of the packages", () => {
    for (const status of ["in_progress", "completed"])
      expect(runState(run({ status }), verdict("completed", "success"))).toBe("passed");
  });

  it("is running until there is a verdict, also while failed jobs run again", () => {
    for (const status of ["queued", "in_progress", "waiting"]) {
      expect(runState(run({ status }), verdict("queued"))).toBe("running");
      expect(runState(run({ status }), [])).toBe("running");
    }
  });

  it.each(["failure", "cancelled", "skipped", "timed_out"])("is refused after %s", (conclusion) => {
    for (const status of ["in_progress", "completed"])
      expect(() => runState(run({ status }), verdict("completed", conclusion))).toThrow(
        `did not pass for this commit (${conclusion}): https://github.com/`,
      );
  });

  it("is refused when it ended without a verdict", () => {
    expect(() => runState(run(), [])).toThrow("no verdict");
    expect(() => runState(run(), verdict("queued"))).toThrow("no verdict");
  });
});

describe("the files of the run", () => {
  const needed = packagesOf("desktop", "0.6.0", "stable").map(({ artifact }) => artifact);
  const listed = needed.map((name) => ({ name, expired: false }));
  const beta = packagesOf("desktop", "0.6.0-beta.7", "beta");

  it("are there when each has its artifact", () => {
    for (const status of ["in_progress", "completed"])
      expect(filesState(run({ status }), needed, listed)).toBe("there");
  });

  it("may still come while the run goes on, and those of the beta are others", () => {
    const others = [...listed.slice(1), ...beta.map(({ artifact }) => ({ name: artifact, expired: false }))];
    expect(filesState(run({ status: "in_progress" }), needed, others)).toBe("running");
    expect(() => filesState(run(), needed, others)).toThrow(
      "did not make unreleased-desktop-0.6.0-Linux: choose",
    );
  });

  it("are gone for good once GitHub deleted them", () => {
    const old = listed.map((each, index) => ({ ...each, expired: index === 1 }));
    for (const status of ["in_progress", "completed"])
      expect(() => filesState(run({ status }), needed, old)).toThrow(
        "deleted unreleased-desktop-0.6.0-Windows after 90 days",
      );
  });
});
