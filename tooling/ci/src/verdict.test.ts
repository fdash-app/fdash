import { describe, expect, it } from "vitest";
import { BUILD_JOBS, CONSTANT_JOBS, gatedJobs } from "./gated-jobs.ts";
import { makePlan, type Plan } from "./plan.ts";
import { type JobResults, verdictProblems } from "./verdict.ts";

const plan = (passes: (key: string) => boolean, ref = "refs/heads/ci/next"): Promise<Plan> =>
  makePlan(
    [{ path: "package.json", content: "1" }],
    { linux: "ubuntu24-1", "linux-desktop": "ubuntu24-1", "linux-arm64": "ubuntu24-1", windows: "win25-1" },
    { name: "push", ref, hasPackages: true },
    (key) => Promise.resolve(passes(key)),
  );
const everything = await plan(() => false);
const nothing = await plan(() => true);
const dev = await plan(() => true, "refs/heads/dev");

/** What GitHub says when the jobs do what the plan tells them. */
function resultsOf({ jobs, builds }: Plan): JobResults {
  const result = (runs: boolean) => ({ result: runs ? "success" : "skipped" });
  return {
    ...Object.fromEntries(CONSTANT_JOBS.map((id) => [id, result(true)])),
    ...Object.fromEntries(gatedJobs.map(([id]) => [id, result((jobs[id] ?? []).length > 0)])),
    ...Object.fromEntries(BUILD_JOBS.map((id) => [id, result(builds.includes(id))])),
  };
}

describe("the verdict on a run", () => {
  it("is good when everything ran, when all of it passed before, and in between", async () => {
    const onlyWindows = await plan((key) => !key.includes("windows"));
    expect(onlyWindows.builds).toEqual(["core-windows", "release-shared", "release-windows-x64"]);
    for (const each of [everything, nothing, onlyWindows, dev])
      expect(verdictProblems(resultsOf(each), each)).toEqual([]);
  });

  it.each(["failure", "cancelled", "skipped", "missing"])("is bad when a needed job is %s", (result) => {
    const good = resultsOf(everything);
    for (const id of Object.keys(good))
      expect(verdictProblems({ ...good, [id]: { result } }, everything), id).toEqual([
        `${id}: ${result} instead of success`,
      ]);
  });

  it("is bad without a plan", () => {
    expect(verdictProblems(resultsOf(everything), undefined)).toHaveLength(1);
  });

  it("is bad when a part was left out without a record", () => {
    const [, ...rest] = everything.jobs.e2e ?? [];
    const lost = { ...everything, jobs: { ...everything.jobs, e2e: rest } };
    expect(verdictProblems(resultsOf(everything), lost)).toEqual([
      "e2e: desktop-chromium 1/5 was left out without a record of a pass",
    ]);
    const { docker: _record, ...passed } = nothing.passed;
    expect(verdictProblems(resultsOf(nothing), { ...nothing, passed })).toHaveLength(1);
    const other = { ...nothing.passed, docker: nothing.passed.startup ?? "" };
    expect(verdictProblems(resultsOf(nothing), { ...nothing, passed: other })).toHaveLength(1);
  });

  it("lets only a run that packages for good leave them out, and nothing else", () => {
    expect(dev.leftToPackages).toHaveLength(4);
    // Each part, and each job that built for it.
    expect(verdictProblems(resultsOf(dev), { ...dev, leftToPackages: [] })).toHaveLength(8);
    expect(verdictProblems(resultsOf(dev), { ...dev, full: true }).length).toBeGreaterThan(4);
    const { startup: _record, ...passed } = dev.passed;
    const lost = { ...dev, passed, leftToPackages: [...dev.leftToPackages, "startup"] };
    expect(verdictProblems(resultsOf(lost), lost)).toEqual([
      "startup: Linux was left out without a record of a pass",
    ]);
  });

  it("accepts no record in a full run", () => {
    expect(verdictProblems(resultsOf(nothing), { ...nothing, full: true })).toHaveLength(
      gatedJobs.flatMap(([, { parts }]) => parts).length,
    );
  });

  it("is bad when a job ran that should not have, or that nobody knows", () => {
    const good = resultsOf(nothing);
    expect(verdictProblems({ ...good, e2e: { result: "failure" } }, nothing)).toHaveLength(1);
    expect(verdictProblems({ ...good, other: { result: "success" } }, nothing)).toHaveLength(1);
  });
});
