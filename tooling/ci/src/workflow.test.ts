import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { BUILD_JOBS, buildsFor, CONSTANT_JOBS, gatedJobs, RUNNERS } from "./gated-jobs.ts";
import { workflowJobs } from "./workflow-jobs.ts";

/** The workflow does what the tables of this folder say: a job that only one of them has would never fail a run. */
const text = readFileSync(join(import.meta.dirname, "../../../.github/workflows/ci.yml"), "utf8");
const VERDICT = "ci";
/** What only a run of `dev` does, beside the verdict. */
const BESIDE = ["packages", "packages-image", "packages-desktop", "beta"];

const jobs = workflowJobs(text);
const job = (id: string) => jobs.get(id) ?? "";
const needsOf = (id: string) => {
  const block = job(id);
  const line = /^ {4}needs: \[?([^\]\n]+)\]?$/m.exec(block)?.[1];
  if (line !== undefined) return line.split(", ");
  const list = /^ {4}needs:\n((?: {6}- .+\n)+)/m.exec(block)?.[1] ?? "";
  return [...list.matchAll(/- (.+)/g)].map(([, id = ""]) => id);
};
const KNOWN = [...CONSTANT_JOBS, ...BUILD_JOBS, ...gatedJobs.map(([id]) => id)];

describe("the workflow ci.yml", () => {
  it("has the jobs of the tables, and the verdict waits for these alone", () => {
    expect([...jobs.keys()].sort()).toEqual([...KNOWN, VERDICT, ...BESIDE].sort());
    expect(needsOf(VERDICT).sort()).toEqual([...KNOWN].sort());
    expect(job(VERDICT)).toContain("    if: always()\n");
    expect(job(VERDICT)).toMatch(/NEEDS: \$\{\{ toJSON\(needs\) \}\}\n/);
  });

  it("cancels no run of dev, since each may be released", () => {
    expect(text).toContain(
      "github.event_name == 'push' && github.ref == 'refs/heads/dev' && github.sha || github.ref }}\n",
    );
  });

  it("goes on after no failure", () => {
    expect(text).not.toContain("continue-on-error");
  });

  it("runs the constant jobs always", () => {
    for (const id of CONSTANT_JOBS) expect(job(id), id).not.toMatch(/^ {4}if:/m);
  });

  it("asks every runner for its image, by the names of the table", () => {
    const listed = [...job("images").matchAll(/- \{ id: (\S+), runner: (\S+) \}/g)];
    expect(Object.fromEntries(listed.map(([, id, runner]) => [id, runner]))).toEqual(RUNNERS);
    for (const id of Object.keys(RUNNERS))
      expect(job("images")).toContain(`      ${id}: \${{ steps.image.outputs.${id} }}\n`);
  });

  it("lets the planner and the builders read other runs, and nobody else", () => {
    const readers = [...jobs].flatMap(([id, block]) =>
      block.includes("\n      actions: read\n") ? [id] : [],
    );
    expect(readers.sort()).toEqual(["plan", ...BUILD_JOBS].sort());
  });

  it.each(["build-core", "build-release-files"])(
    "takes the build of another run in %s only to build on it",
    (name) => {
      const action = readFileSync(
        join(import.meta.dirname, `../../../.github/actions/${name}/action.yml`),
        "utf8",
      );
      expect(action.replaceAll("\r\n", "\n")).toMatch(
        /- id: taken\n {6}if: inputs\.fresh != 'true' && github\.event_name != 'pull_request' && .+\n {6}uses: \.\/\.github\/actions\/take-build\n/,
      );
      expect(action).toContain("uses: ./.github/actions/keep-build");
    },
  );

  it.each(BUILD_JOBS)("runs %s when the plan names it", (id) => {
    expect(needsOf(id)).toEqual(["plan"]);
    expect(job(id)).toContain(`    if: contains(fromJSON(needs.plan.outputs.plan).builds, '${id}')\n`);
  });

  it.each(gatedJobs)(
    "runs the parts of %s that the plan names, and records them at the end",
    (id, { takes, parts }) => {
      const planned = `fromJSON(needs.plan.outputs.plan).jobs['${id}']`;
      expect(job(id)).toMatch(/^ {4}if: \$\{\{ .+ \}\}$/m);
      expect(job(id)).toContain(`${planned}[0].id }}\n`);
      expect(job(id)).toContain(`        include: \${{ ${planned} }}\n`);
      // Without a condition of its own, which could record a failure.
      expect(job(id).split("record-pass")).toHaveLength(2);
      expect(job(id)).toMatch(
        /\n {6}- uses: \.\/\.github\/actions\/record-pass\n {8}with:\n {10}pass: \$\{\{ matrix\.pass \}\}\n(\n( {2}#.*\n\n)?)?$/,
      );
      const builds = new Set(parts.flatMap((part) => buildsFor({ takes }, part)));
      expect(needsOf(id)).toEqual(["plan", ...builds]);
      expect(job(id).includes("uses: ./.github/actions/core\n")).toBe(takes === "core");
      expect(/uses: \.\/\.github\/actions\/(release-files|build-image|package-desktop)\n/.test(job(id))).toBe(
        takes === "release",
      );
      // One of two needed jobs may be left out: then only a failure keeps this one from running.
      if (needsOf(id).length > 2) expect(job(id)).toContain("if: ${{ !failure() && !cancelled() && ");
    },
  );
});
