import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { mainCiPath, mainCiProblem, parseRuns, type WorkflowRun } from "./main-ci.ts";

const COMMIT = "2270cfdbb";
const run = (changes: Partial<WorkflowRun> = {}): WorkflowRun => ({
  number: 7,
  commit: COMMIT,
  branch: "main",
  event: "push",
  status: "completed",
  conclusion: "success",
  url: "https://github.com/fdash-app/fdash/actions/runs/7",
  ...changes,
});

describe("the CI of main for a released commit", () => {
  it("lets the commit be published when it passed", () => {
    expect(mainCiProblem(COMMIT, [run()])).toBeUndefined();
  });

  it("does not when nothing ran on main", () => {
    expect(mainCiProblem(COMMIT, [])).toContain("has not run on main");
  });

  it.each([
    ["another commit", { commit: "cde72eee5" }],
    ["dev", { branch: "dev" }],
    ["a pull request from a branch called main", { event: "pull_request" }],
    ["a start by hand", { event: "workflow_dispatch" }],
  ])("takes no run of %s for it", (_, changes) => {
    expect(mainCiProblem(COMMIT, [run(changes)])).toContain("has not run on main");
    const failed = run({ ...changes, number: 8, conclusion: "failure" });
    expect(mainCiProblem(COMMIT, [failed, run()])).toBeUndefined();
  });

  it.each(["queued", "in_progress", "waiting", "pending"])("refuses while it is %s", (status) => {
    const problem = mainCiProblem(COMMIT, [run({ status, conclusion: null })]);
    expect(problem).toContain(`not finished for ${COMMIT} (${status}): https://github.com/`);
  });

  it.each(["failure", "cancelled", "timed_out", "skipped", "neutral", "action_required", "stale", null])(
    "refuses when it ended as %s",
    (conclusion) => {
      expect(mainCiProblem(COMMIT, [run({ conclusion })])).toContain("did not pass");
    },
  );

  it("goes by the newest run, in whatever order they come", () => {
    const older = run({ number: 6, conclusion: "cancelled" });
    expect(mainCiProblem(COMMIT, [older, run()])).toBeUndefined();
    expect(mainCiProblem(COMMIT, [run(), older])).toBeUndefined();
    const newer = run({ number: 8, status: "in_progress", conclusion: null });
    expect(mainCiProblem(COMMIT, [run(), newer])).toContain("not finished");
  });
});

describe("the answer of GitHub", () => {
  const listed = {
    run_number: 7,
    head_sha: COMMIT,
    head_branch: "main",
    event: "push",
    status: "completed",
    conclusion: "success",
    html_url: run().url,
  };

  it("is asked for this commit on main", () => {
    expect(mainCiPath(COMMIT)).toBe(
      `/actions/workflows/ci.yml/runs?head_sha=${COMMIT}&branch=main&event=push&per_page=100`,
    );
  });

  it("is read, and anything else is refused", () => {
    expect(parseRuns({ total_count: 1, workflow_runs: [listed] })).toEqual([run()]);
    expect(parseRuns({ workflow_runs: [{ ...listed, conclusion: null }] })).toEqual([
      run({ conclusion: null }),
    ]);
    const { conclusion: _, ...without } = listed;
    for (const wrong of [
      null,
      { message: "Not Found" },
      { workflow_runs: {} },
      ...[1, {}, without, { ...listed, status: null }].map((each) => ({ workflow_runs: [each] })),
    ])
      expect(() => parseRuns(wrong)).toThrow();
  });
});

const workflow = (name: string) =>
  readFileSync(join(import.meta.dirname, "../../../.github/workflows", name), "utf8");

describe("the workflow release.yml", () => {
  const text = workflow("release.yml");
  const job = (id: string) =>
    text.split(/^(?= {2}[a-z-]+:$)/m).find((block) => block.startsWith(`  ${id}:\n`)) ?? "";
  const CHECK = 'node tooling/release/src/cli.ts check-ci "$GITHUB_SHA"';

  it.each([
    ["publish-image", "docker/login-action"],
    ["desktop-draft", "gh release create"],
  ])("asks for it in %s before %s", (id, use) => {
    const [before = "", ...after] = job(id).split(CHECK);
    expect(after).toHaveLength(1);
    expect(before).not.toContain(use);
    expect(after[0]).toContain(use);
    expect(before).toContain("      actions: read\n");
    // The step has no condition and its failure ends the job.
    expect(before.slice(before.lastIndexOf("      - name:"))).not.toMatch(/\bif:/);
    expect(job(id)).not.toMatch(/^ +(?:- )?(?:continue-on-error:|if:.*(?:always|cancelled|failure)\()/m);
  });

  it("publishes the commit it asked for, not what the tag names by then", () => {
    expect(job("image")).toContain(`      ref: \${{ github.sha }}\n`);
    expect(job("publish-image")).toContain(' "$GITHUB_SHA" "$RUNNER_TEMP/image-digests.txt" <<< "$TAGS"');
    expect(job("publish-image")).not.toMatch(/ref: \$\{\{ github\.event\.release/);
  });

  it("publishes the images that were checked for the tag, and builds none", () => {
    expect(job("publish-image")).not.toMatch(/build-push-action|docker build |image\.yml/);
    expect(job("image")).toContain(
      "if: github.event_name == 'workflow_dispatch' || (github.event_name == 'push'",
    );
    const steps = workflow("image.yml").split(/^ {6}- /m);
    const at = (part: string) => steps.findIndex((step) => step.includes(part));
    // Checked is what the registry gives back, and nobody hears its digest before.
    const order = [
      "build-push-action",
      'docker pull "$PUSHED"',
      "check-image.sh fdash:checked",
      "id: digest",
    ];
    expect(order.map(at)).toEqual(order.map(at).toSorted((a, b) => a - b));
    expect(order.map(at)).not.toContain(-1);
    expect(steps.filter((step) => step.includes("build-push-action"))).toHaveLength(1);
  });
});
