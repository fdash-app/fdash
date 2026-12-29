import { execFile } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, utimes, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { promisify } from "node:util";
import { afterEach, beforeEach, expect, it } from "vitest";
import { withoutRepository } from "./own-repository.ts";
import { lineProblem, raisedChangelog, readLines } from "./release-lines.ts";
import { packagedVersions, snapshot } from "./repository.ts";

const TEST_TMP = join(import.meta.dirname, "../../../.test-tmp");
let root: string;

const git = (...args: string[]) =>
  promisify(execFile)("git", ["-c", "user.name=t", "-c", "user.email=t@example.org", ...args], {
    cwd: root,
    env: { ...withoutRepository(process.env), GIT_COMMITTER_DATE: "2026-12-29T23:30:00Z" },
  });
async function write(files: Readonly<Record<string, string>>): Promise<void> {
  for (const [file, text] of Object.entries(files)) {
    await mkdir(dirname(join(root, file)), { recursive: true });
    await writeFile(join(root, file), text);
  }
}
async function commit(files: Readonly<Record<string, string>> = {}): Promise<void> {
  await write(files);
  await git("add", ".");
  await git("commit", "--quiet", "--allow-empty", "--message", "test: a commit");
}

const LINES = {
  server: { version: "package.json", changelog: "CHANGELOG.md" },
  desktop: { version: "apps/desktop/package.json", changelog: "apps/desktop/CHANGELOG.md" },
};
const manifest = (version: string) => `{ "version": "${version}" }`;
const sections = (...parts: string[]) => `${["# Changes", ...parts].join("\n\n")}\n`;
const FIXED = "### Fixed\n\n- A line.";
const ADDED = "### Added\n\n- News.";

/** What the lines say is wrong, and what `release:raise` makes of them. */
async function state() {
  const lines = await readLines(root);
  return {
    problems: lines.flatMap((line) => lineProblem(line) ?? []),
    coming: lines.map(({ coming }) => coming.text),
  };
}
async function raise(): Promise<void> {
  for (const each of await readLines(root))
    await write({
      [LINES[each.line].changelog]: await raisedChangelog(each, root),
      [LINES[each.line].version]: manifest(each.coming.text),
    });
}
const read = (file: string) => readFile(join(root, file), "utf8");

beforeEach(async () => {
  await mkdir(TEST_TMP, { recursive: true });
  root = await mkdtemp(join(TEST_TMP, "release-lines-"));
  await git("init", "--quiet", "--initial-branch", "dev");
  await commit({
    "package.json": manifest("0.14.1"),
    "CHANGELOG.md": sections(`## 0.14.1\n\n${FIXED}`),
    "apps/desktop/package.json": manifest("0.5.0"),
    "apps/desktop/CHANGELOG.md": sections(`## 0.5.0\n\n${ADDED}`),
    "rust/a.rs": "1",
    "docs/a.md": "1",
  });
  await git("tag", "v0.14.1");
  await git("tag", "desktop-v0.5.0");
});
afterEach(() => rm(root, { recursive: true, force: true }));

it("asks for no version while nothing that ships changed", async () => {
  await commit({ "docs/a.md": "2", "rust/crates/a/tests/a.rs": "2" });
  expect(await state()).toEqual({ problems: [], coming: ["0.14.1", "0.5.0"] });
  await raise();
  expect(await read("CHANGELOG.md")).toBe(sections(`## 0.14.1\n\n${FIXED}`));
}, 30_000);

it("raises both lines after a change of the core, and the desktop line alone after one of the app", async () => {
  // Not committed yet, as when somebody runs the command.
  await write({ "apps/desktop/src/main.ts": "2" });
  expect((await state()).coming).toEqual(["0.14.1", "0.5.1"]);
  await write({ "rust/a.rs": "2" });
  const { problems, coming } = await state();
  expect(coming).toEqual(["0.14.2", "0.5.1"]);
  expect(problems).toEqual([
    expect.stringContaining("since v0.14.1 it has to be 0.14.2: run pnpm release:raise"),
    expect.stringContaining("since desktop-v0.5.0 it has to be 0.5.1: run pnpm release:raise"),
  ]);
  await raise();
  expect(await state()).toEqual({ problems: [], coming: ["0.14.2", "0.5.1"] });
  expect(await read("CHANGELOG.md")).toBe(sections("## 0.14.2", `## 0.14.1 - 2026-12-29\n\n${FIXED}`));
}, 30_000);

it("refuses a new line in a released section, and takes it to the next one", async () => {
  await write({ "CHANGELOG.md": sections(`## 0.14.1\n\n${ADDED}\n\n${FIXED}`) });
  expect((await state()).problems[0]).toContain("the section of 0.14.1 has changed, but v0.14.1 is out");
  await raise();
  expect(await read("CHANGELOG.md")).toBe(
    sections(`## 0.15.0\n\n${ADDED}`, `## 0.14.1 - 2026-12-29\n\n${FIXED}`),
  );
  // The app has the news inside.
  expect(await state()).toEqual({ problems: [], coming: ["0.15.0", "0.6.0"] });
}, 30_000);

it("raises once, further only for a change that needs more, and never back", async () => {
  await write({ "rust/a.rs": "2" });
  await raise();
  await commit();
  const with_ = (heading: string, body: string) =>
    sections(`## ${heading}\n\n${body}`, `## 0.14.1 - 2026-12-29\n\n${FIXED}`);
  await write({ "CHANGELOG.md": with_("0.14.2", ADDED) });
  expect((await state()).problems[0]).toContain("has to be 0.15.0");
  await raise();
  expect(await read("CHANGELOG.md")).toBe(with_("0.15.0", ADDED));
  await commit({ "CHANGELOG.md": with_("0.15.0", `${ADDED}\n- More.`) });
  expect(await state()).toEqual({ problems: [], coming: ["0.15.0", "0.6.0"] });
  await write({ "CHANGELOG.md": with_("0.15.0", FIXED) });
  expect((await state()).coming).toEqual(["0.15.0", "0.6.0"]);
}, 30_000);

it("finds a version that only one of the files has, and a released section that is not as it was", async () => {
  await write({ "package.json": manifest("0.14.2") });
  expect((await state()).problems[0]).toContain('begins with "0.14.1" and package.json says 0.14.2');
  await raise();
  expect((await state()).problems).toEqual([]);
  const text = await read("CHANGELOG.md");
  await write({ "CHANGELOG.md": text.replace("- A line.", "- Another line.") });
  expect((await state()).problems[0]).toContain("is not the one that v0.14.1 has");
}, 30_000);

// Fails without the care of `snapshot` only where a copied file gets a new time, as on Linux.
it("sees a change of the same length in the second in which the file was committed", async () => {
  const second = new Date("2026-12-29T12:00:00Z");
  const at = (file: string) => utimes(join(root, file), second, second);
  await git("config", "core.trustctime", "false");
  await write({ "package.json": '{ "version": "0.14.1", "a": 1 }' });
  await at("package.json");
  await commit();
  await at(".git/index");
  const before = await snapshot(root);
  await write({ "package.json": '{ "version": "0.14.2", "a": 1 }' });
  await at("package.json");
  expect(await snapshot(root)).not.toBe(before);
}, 30_000);

it("numbers the betas of a line from the commit that set its version, along the first parents", async () => {
  await commit({ "rust/a.rs": "2" });
  expect(await packagedVersions("beta", root)).toEqual({ server: "0.14.1", desktop: "0.5.0" });
  await raise();
  await commit();
  expect(await packagedVersions("beta", root)).toEqual({ server: "0.14.2-beta.1", desktop: "0.5.1-beta.1" });
  await git("tag", "v0.14.2");
  expect((await packagedVersions("beta", root)).server).toBe("0.14.2-beta.1");
  await git("tag", "--delete", "v0.14.2");
  // Something else in the file is no new version, and a merge is one commit, however many it brings.
  await commit({ "package.json": '{ "version": "0.14.2", "private": true }' });
  await git("checkout", "--quiet", "-b", "feature");
  await commit({ "a.txt": "a" });
  await commit({ "package.json": manifest("0.15.0") });
  await git("checkout", "--quiet", "dev");
  await commit({ "b.txt": "b" });
  expect(await packagedVersions("beta", root)).toEqual({ server: "0.14.2-beta.3", desktop: "0.5.1-beta.3" });
  await git("merge", "--quiet", "--no-ff", "--message", "chore: merge", "feature");
  expect(await packagedVersions("beta", root)).toEqual({ server: "0.15.0-beta.1", desktop: "0.5.1-beta.4" });
  expect(await packagedVersions("stable", root)).toEqual({ server: "0.15.0", desktop: "0.5.1" });
}, 30_000);
