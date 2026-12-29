import { describe, expect, it } from "vitest";
import type { TreeFile } from "./content-hash.ts";
import { type BuildJob, gatedJobs, RUNNERS, type Runner } from "./gated-jobs.ts";
import { isFull, makePlan, type Plan, planSummary, type RunEvent } from "./plan.ts";
import { type CacheEntry, type Images, parseEntries, provesPass, recordKey } from "./records.ts";

const BRANCH: RunEvent = { name: "push", ref: "refs/heads/ci/next", hasPackages: true };
const DEV: RunEvent = { ...BRANCH, ref: "refs/heads/dev" };
const IMAGES: Images = {
  linux: "ubuntu24-1",
  "linux-desktop": "ubuntu24-1",
  "linux-arm64": "arm24-1",
  windows: "win25-1",
};
const TREE: readonly TreeFile[] = [
  "package.json",
  "docs/testing.md",
  "apps/web/src/main.tsx",
  "apps/web/src/infrastructure/text-logic/text-lines.ts",
  "apps/web/src/infrastructure/text-logic/text-logic.ts",
  "apps/web/vite.config.ts",
  "apps/desktop/src/main.ts",
  "packages/contracts/src/index.ts",
  "rust/Cargo.lock",
  "e2e/smoke.spec.ts",
  "e2e/electron/desktop-app.spec.ts",
  "tooling/conformance/src/cli.ts",
].map((path) => ({ path, content: "1" }));

const changed = (path: string) => [...TREE.filter((file) => file.path !== path), { path, content: "2" }];
const running = (plan: Plan) =>
  Object.entries(plan.jobs).flatMap(([id, entries]) => (entries.length > 0 ? [id] : []));
const never = () => Promise.resolve(false);
const runnerOf = (label: string) =>
  (Object.keys(RUNNERS) as Runner[]).find((runner) => RUNNERS[runner] === label) ?? "linux";

/** The records that a run of everything leaves. */
async function recordsOf(tree: readonly TreeFile[], images = IMAGES): Promise<ReadonlySet<string>> {
  const { jobs } = await makePlan(tree, images, BRANCH, never);
  const entries = Object.values(jobs).flat();
  return new Set(entries.map(({ pass, runner }) => recordKey(pass, images[runnerOf(runner)])));
}

async function planAfter(tree: readonly TreeFile[], event = BRANCH, images = IMAGES): Promise<Plan> {
  const records = await recordsOf(TREE);
  return makePlan(tree, images, event, (key) => Promise.resolve(records.has(key)));
}

const EVERYTHING = gatedJobs.map(([id]) => id);
const ALL_BUILDS: readonly BuildJob[] = [
  ...(["core-linux", "core-windows"] as const),
  ...(["release-linux-arm64", "release-linux-x64", "release-shared", "release-windows-x64"] as const),
];
/** What a change of the web app alone runs. */
const WEB = ["startup", "e2e", "desktop"];

describe("the plan of a run", () => {
  it("runs everything where nothing passed before", async () => {
    const plan = await makePlan(TREE, IMAGES, BRANCH, never);
    expect(running(plan)).toEqual(EVERYTHING);
    expect(plan).toMatchObject({ full: false, passed: {}, leftToPackages: [] });
    expect(plan.builds).toEqual(ALL_BUILDS);
    const ids = Object.values(plan.jobs).flatMap((entries) => entries.map(({ id }) => id));
    expect(new Set(ids).size).toBe(ids.length);
  });

  it("runs nothing of it when only documents changed", async () => {
    const plan = await planAfter(changed("docs/testing.md"));
    expect(running(plan)).toEqual([]);
    expect(plan.builds).toEqual([]);
    expect(Object.keys(plan.passed)).toHaveLength(gatedJobs.flatMap(([, { parts }]) => parts).length);
  });

  it.each([
    ["apps/web/src/main.tsx", WEB],
    ["apps/web/src/infrastructure/text-logic/text-lines.ts", WEB],
    ["apps/web/src/infrastructure/text-logic/text-logic.ts", ["conformance", ...WEB]],
    ["packages/ui-kit/src/button.tsx", WEB],
    ["packages/web-core/src/index.ts", WEB],
    ["apps/web/vite.config.ts", [...WEB, "docker", "desktop-package"]],
    ["apps/web/a-new-folder/file.ts", [...WEB, "docker", "desktop-package"]],
    ["e2e/smoke.spec.ts", ["e2e", "desktop"]],
    ["e2e/electron/desktop-app.spec.ts", ["desktop", "desktop-package"]],
    ["tooling/conformance/src/cli.ts", ["conformance", "faults", "desktop-package"]],
    ["apps/desktop/src/main.ts", ["rust", "rust-timing", "conformance", "desktop", "desktop-package"]],
    ["rust/Cargo.lock", EVERYTHING],
    ["packages/contracts/src/index.ts", EVERYTHING],
    ["package.json", EVERYTHING],
    ["rust/shared/text-model/src/lib.rs", EVERYTHING],
    ["Dockerfile", EVERYTHING],
    ["tooling/docker/entrypoint.sh", EVERYTHING],
    ["a-new-folder/file.ts", EVERYTHING],
  ])("after a change of %s runs %j", async (path, jobs) => {
    expect(running(await planAfter(changed(path)))).toEqual(jobs);
  });

  it("keeps the name of the built core when only the web changed", async () => {
    const [before, web, core] = await Promise.all(
      [TREE, changed("apps/web/src/main.tsx"), changed("rust/Cargo.lock")].map((tree) => planAfter(tree)),
    );
    expect(web?.coreContent).toBe(before?.coreContent);
    expect(core?.coreContent).not.toBe(before?.coreContent);
  });

  it("runs the process suite, and not all of its job, when the calls of the text logic changed", async () => {
    const plan = await planAfter(changed("apps/web/src/infrastructure/text-logic/text-logic.ts"));
    expect(plan.jobs.conformance?.map(({ id }) => id)).toEqual(["conformance-linux", "conformance-windows"]);
  });

  it("gives every shard of a project the same shares, one for each", async () => {
    const { jobs } = await makePlan(TREE, IMAGES, BRANCH, never);
    for (const [project, shards] of Object.entries(Object.groupBy(jobs.e2e ?? [], (e) => e.project ?? ""))) {
      const count = shards?.length ?? 0;
      expect(shards?.map(({ shard }) => shard)).toEqual(
        Array.from({ length: count }, (_, index) => `${index + 1}/${count}`),
      );
      const [shares = "", ...others] = new Set(shards?.map((entry) => entry.shares));
      expect(others, project).toEqual([]);
      expect(shares).toMatch(new RegExp(`^[1-9]\\d*(:[1-9]\\d*){${count - 1}}$`));
    }
  });

  it("runs again only the parts of a system whose image is new", async () => {
    const plan = await planAfter(TREE, BRANCH, { ...IMAGES, windows: "win25-2" });
    const runners = Object.values(plan.jobs).flatMap((entries) => entries.map(({ runner }) => runner));
    expect(new Set(runners)).toEqual(new Set(["windows-latest"]));
    expect(plan.builds).toEqual(["core-windows", "release-shared", "release-windows-x64"]);
  });

  it("runs only the part that did not pass", async () => {
    const records = await recordsOf(TREE);
    const plan = await makePlan(TREE, IMAGES, BRANCH, (key) =>
      Promise.resolve(records.has(key) && !key.startsWith("passed-e2e-android-chromium-2-")),
    );
    expect(running(plan)).toEqual(["e2e"]);
    expect(plan.jobs.e2e).toMatchObject([
      { project: "android-chromium", shard: "2/3", runner: "ubuntu-latest" },
    ]);
    expect(planSummary(plan)).toContain("| e2e (android-chromium 2/3) | runs |");
  });

  it("builds what is released only for who takes it", async () => {
    const plan = await planAfter(changed("apps/web/src/main.tsx"));
    expect(plan.builds).toEqual(["core-linux", "core-windows", "release-linux-x64", "release-shared"]);
  });

  it.each([
    { name: "workflow_dispatch", ref: "refs/heads/dev", hasPackages: true },
    { name: "workflow_dispatch", ref: "refs/heads/ci/next", hasPackages: true },
  ])("runs everything when started by hand ($ref), and asks for no record", async (event) => {
    const asked: string[] = [];
    const plan = await makePlan(TREE, IMAGES, event, (key) => {
      asked.push(key);
      return Promise.resolve(true);
    });
    expect(asked).toEqual([]);
    expect(plan).toMatchObject({ full: true, leftToPackages: [] });
    const ran = Object.values(plan.jobs).flatMap((entries) => entries.map(({ id }) => id));
    expect(ran).toEqual(gatedJobs.flatMap(([, job]) => job.parts.map(({ id }) => id)));
  });

  it("leaves the image and the desktop packages of dev to the jobs that make them for good", async () => {
    const plan = await planAfter(changed("rust/Cargo.lock"), DEV);
    expect(running(plan)).toEqual(EVERYTHING.filter((id) => !["docker", "desktop-package"].includes(id)));
    expect(plan.leftToPackages).toEqual([
      "docker",
      "docker-arm64",
      "desktop-package-linux",
      "desktop-package-windows",
    ]);
    // Those jobs take what this run compiles.
    expect(plan.builds).toEqual(ALL_BUILDS);
    expect(planSummary(plan)).toContain("| docker (arm64) | packaged beside the verdict |");
    expect((await planAfter(TREE, DEV)).builds).toEqual(ALL_BUILDS.filter((id) => id.startsWith("release-")));
  });

  it("checks them as any other part while dev is what is released, and on every other branch", async () => {
    for (const event of [
      { ...DEV, hasPackages: false },
      { name: "pull_request", ref: "refs/pull/1/merge", hasPackages: true },
    ]) {
      expect(running(await planAfter(changed("rust/Cargo.lock"), event))).toEqual(EVERYTHING);
      expect(isFull(event)).toBe(false);
    }
  });
});

describe("a record", () => {
  const key = "passed-e2e-1-abc-ubuntu24-1";
  const by = (ref: string, name = key): CacheEntry => ({ key: name, ref });

  it("counts from a branch of the repository", () => {
    expect(provesPass([by("refs/heads/dev")], key)).toBe(true);
    expect(provesPass([by("refs/heads/ci/trial")], key)).toBe(true);
  });

  it("counts neither from a pull request nor under a longer name", () => {
    expect(provesPass([], key)).toBe(false);
    expect(provesPass([by("refs/pull/7/merge"), by("refs/tags/v1.0.0")], key)).toBe(false);
    expect(provesPass([by("refs/heads/dev", `${key}0`)], key)).toBe(false);
  });

  it("is read from the answer of GitHub, and anything else is refused", () => {
    const answer = { total_count: 1, actions_caches: [{ id: 1, key, ref: "refs/heads/dev", version: "x" }] };
    expect(parseEntries(answer)).toEqual([by("refs/heads/dev")]);
    for (const wrong of [
      null,
      {},
      { actions_caches: {} },
      { actions_caches: [{ key }] },
      { actions_caches: [1] },
    ])
      expect(() => parseEntries(wrong)).toThrow();
  });
});
