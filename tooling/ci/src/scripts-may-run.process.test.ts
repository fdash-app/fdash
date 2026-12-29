import { execFileSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";

const REPO = join(import.meta.dirname, "../../..");
const GITHUB = join(REPO, ".github");
const texts = [
  ...readdirSync(join(GITHUB, "workflows")).map((name) => join(GITHUB, "workflows", name)),
  ...readdirSync(join(GITHUB, "actions")).map((name) => join(GITHUB, "actions", name, "action.yml")),
].map((file) => readFileSync(file, "utf8"));

it("lets every script run that a workflow names, also one that was made on Windows", () => {
  const scripts = new Set(
    texts.flatMap((text) => text.match(/(?<!source )\b(?:tooling|deploy)\/[\w./-]+\.sh\b/g) ?? []),
  );
  expect(scripts).toContain("tooling/docker/publish-image.sh");
  const listed = execFileSync("git", ["ls-files", "--stage", "--", ...scripts], {
    cwd: REPO,
    encoding: "utf8",
  });
  const modes = listed.trim().split("\n");
  expect(modes).toHaveLength(scripts.size);
  expect(modes.filter((line) => !line.startsWith("100755 "))).toEqual([]);
});
