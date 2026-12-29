import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { workflowJobs } from "./workflow-jobs.ts";

/** Who may publish, on what, and in which order (docs/releasing.md). A mistake here would show only at a release. */
const GITHUB = join(import.meta.dirname, "../../../.github");
const read = (path: string) => readFileSync(join(GITHUB, path), "utf8").replaceAll("\r\n", "\n");
const names = readdirSync(join(GITHUB, "workflows"));
const release = read("workflows/release.yml");
const ci = read("workflows/ci.yml");
const PUBLISHERS = ["ci.yml beta", "release.yml desktop", "release.yml server"];

/** Every job of every workflow that says something about a pattern, as `<file> <job>`. */
const jobsWith = (pattern: RegExp) =>
  names
    .flatMap((name) =>
      [...workflowJobs(read(`workflows/${name}`))].flatMap(([id, block]) =>
        pattern.test(block) ? [`${name} ${id}`] : [],
      ),
    )
    .sort();
const triggers = (text: string) => /\non:\n([\s\S]*?)\n(?=\S)/.exec(text)?.[1]?.trimEnd();
const inOrder = (text: string, steps: readonly string[]) => {
  const places = steps.map((step) => text.indexOf(step));
  expect(places, steps.join(" < ")).not.toContain(-1);
  expect(places).toEqual([...places].sort((a, b) => a - b));
};

describe("what publishes", () => {
  it("is started by nothing but a push to its branch of this repository", () => {
    expect(triggers(release)).toBe("  push:\n    branches: [main]");
    expect(workflowJobs(release).get("find")).toContain("    if: github.repository == 'fdash-app/fdash'\n");
    expect(triggers(ci)).not.toMatch(/main|tags|release/);
    expect(workflowJobs(ci).get("packages")).toContain(
      "github.event_name == 'push' && github.ref == 'refs/heads/dev'",
    );
    for (const id of ["packages-image", "packages-desktop", "beta"])
      expect(workflowJobs(ci).get(id), id).toMatch(
        /needs: (packages|\[packages, .+\])\n {4}if: .*needs\.packages\./,
      );
  });

  it("has its rights in the jobs that publish, and nowhere else", () => {
    expect(jobsWith(/packages: write/)).toEqual(["ci.yml beta", "release.yml server"]);
    expect(jobsWith(/contents: write/)).toEqual(["release.yml desktop", "release.yml server"]);
    expect(jobsWith(/DOCKERHUB_(USERNAME|TOKEN)/)).toEqual(["release.yml server"]);
    expect(release).toContain("\npermissions: {}\n");
    expect(ci).toContain("\npermissions:\n  contents: read\n\n");
    for (const name of names) expect(read(`workflows/${name}`), name).not.toContain("write-all");
  });

  it("takes files of another run only at a release", () => {
    expect(jobsWith(/run-id:/)).toEqual(["release.yml desktop", "release.yml server"]);
    expect(PUBLISHERS).toEqual(expect.arrayContaining(jobsWith(/publish-image\.sh|cli\.ts publish/)));
  });

  it("waits for the run of dev, and builds nothing on main", () => {
    expect(workflowJobs(release).get("find")).toContain("cli.ts find-run");
    for (const id of ["server", "desktop"])
      expect(workflowJobs(release).get(id)).toContain("    needs: find\n");
    expect(release).not.toMatch(/uses: \.\/\.github|docker buildx build|pnpm|cargo/);
  });

  it("is not cancelled at a release, and publishes what is seen last", () => {
    expect(release).toContain("\nconcurrency:\n  group: release\n  queue: max\n");
    expect(release).not.toContain("cancel-in-progress");
    inOrder(workflowJobs(release).get("server") ?? "", [
      "publish-image.sh",
      "cli.ts publish",
      "moving-tags",
      "move-dev-tag.sh",
      "dockerhub-description",
    ]);
  });

  it("makes a beta public only after CI passed and every part of it is there", () => {
    const publish = workflowJobs(ci).get("beta") ?? "";
    expect(publish).toContain("    needs: [packages, packages-image, packages-desktop, ci]\n");
    expect(publish).toContain("needs.ci.result == 'success'");
    inOrder(publish, ["docker/login-action", "publish-image.sh", "move-dev-tag.sh"]);
  });

  it("publishes the very image that was checked", () => {
    inOrder(read("actions/build-image/action.yml"), [
      "docker buildx build",
      "docker load",
      "check-served-build.ts",
      "check-image.sh",
      "actions/upload-artifact",
    ]);
  });
});
