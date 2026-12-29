import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { CHANGELOG_FILES, releaseChangelog, releaseSectionProblem, versionSection } from "./changelog.ts";
import { changedComponentProblems, lastReleases, lostFingerprintProblems } from "./lost-fingerprints.ts";
import { mainCiPath, mainCiProblem, parseRuns } from "./main-ci.ts";
import { prepareSdk } from "./prepare-sdk.ts";
import { renderReleaseNotes } from "./release-notes.ts";
import {
  parseReleaseTag,
  type ReleaseTag,
  releaseTagProblem,
  unmarkedApiProblem,
  VERSION_FILES,
} from "./release-tag.ts";
import {
  listEarlierTags,
  listTags,
  readApiVersion,
  readFingerprintMarks,
  readFingerprintRelease,
  readKeptComponents,
  readPackageVersion,
  readPluginApiVersion,
  readRepositoryFile,
  writePackageVersion,
  writeRepositoryFile,
} from "./repository.ts";
import { isSdkName, SDKS } from "./sdk-release.ts";
import { entryProblems, executableProblems, megabytes, shapeProblems, stagedShape } from "./staged-shape.ts";
import { stagedTreeProblems } from "./staged-tree.ts";

/** What the last releases marked as released or kept and is not there any more. */
async function lostFingerprints(tag: string): Promise<string | undefined> {
  const releases = lastReleases((await listEarlierTags()).filter((earlier) => earlier !== tag));
  const now = await readFingerprintMarks("HEAD");
  const kept = await readKeptComponents("HEAD");
  const problems: string[] = [];
  for (const release of releases)
    problems.push(
      ...lostFingerprintProblems(release, await readFingerprintMarks(release), now),
      ...changedComponentProblems(release, await readKeptComponents(release), kept, now),
    );
  return problems.length === 0 ? undefined : problems.join("\n");
}

function fail(problem: string): never {
  console.error(problem);
  process.exit(1);
}

function parsedTag(tag: string): ReleaseTag {
  return parseReleaseTag(tag) ?? fail(`${tag} is not a release tag (v<semver> or desktop-v<semver>)`);
}

/** Turns "Unreleased" of the line's changelog into the version of the tag and sets that version. */
async function prepare({ tag, line, version }: ReleaseTag): Promise<void> {
  const versions = { server: "", desktop: "", [line]: version.text };
  const problem = releaseTagProblem(tag, versions);
  if (problem !== undefined) fail(problem);
  if ((await listTags()).includes(tag)) fail(`${tag} exists already: a released version never changes`);
  const file = CHANGELOG_FILES[line];
  const text = await readRepositoryFile(file);
  const today = new Date().toISOString().slice(0, 10);
  let changed: string;
  try {
    changed = releaseChangelog(file, text, version, today);
  } catch (error) {
    fail(error instanceof Error ? error.message : String(error));
  }
  await writeRepositoryFile(file, changed);
  await writePackageVersion(version.text, VERSION_FILES[line]);
  console.log(`${VERSION_FILES[line]} and ${file} say ${version.text} of ${today}`);
}

/** The same for an SDK, which has no tag. */
async function prepareSdkVersion(name: string, version: string | undefined): Promise<void> {
  if (!isSdkName(name) || version === undefined)
    fail(`Usage: cli.ts prepare-sdk ${Object.keys(SDKS).join("|")} <version>`);
  const today = new Date().toISOString().slice(0, 10);
  try {
    const files = await prepareSdk(name, version, today);
    console.log(`${files.join(", ")} say ${version}; nothing is published`);
  } catch (error) {
    fail(error instanceof Error ? error.message : String(error));
  }
}

function variable(name: string): string {
  return process.env[name] || fail(`${name} is not set: this command runs in the workflow release.yml`);
}

/** Fails unless the CI of `main` passed for the commit. No answer of GitHub is no yes. */
async function checkMainCi(commit: string): Promise<void> {
  const url = `${variable("GITHUB_API_URL")}/repos/${variable("GITHUB_REPOSITORY")}${mainCiPath(commit)}`;
  let problem: string | undefined;
  try {
    const response = await fetch(url, {
      headers: { authorization: `Bearer ${variable("GH_TOKEN")}`, accept: "application/vnd.github+json" },
      signal: AbortSignal.timeout(20_000),
    });
    if (!response.ok) throw new Error(`GitHub answered ${response.status}`);
    problem = mainCiProblem(commit, parseRuns(await response.json()));
  } catch (error) {
    problem = `Nobody knows whether the CI of main passed for ${commit}: ${String(error)}. Run the failed jobs of this run again.`;
  }
  // Also at the top of the run's page.
  if (problem !== undefined) fail(`::error::${problem}`);
  console.log(`The CI of main passed for ${commit}`);
}

/**
 * Release tooling for `.github/workflows/release.yml` (docs/releasing.md). Plain Node with no
 * dependencies, so the workflow runs it without installing the workspace:
 *
 * - `prepare <tag>`: turns the section "Unreleased" of the line's changelog into that of the version, dated today, and
 *   sets the version of the line (`changelog.ts`);
 * - `prepare-sdk <name> <version>`: does the same for an SDK of plugin authors (`sdk-release.ts`);
 * - `check-tag <tag>`: fails unless `<tag>` is `v<version>` of the root `package.json` or
 *   `desktop-v<version>` of `apps/desktop/package.json` and the changelog has its section, the versions of both APIs are marked as released, and the
 *   fingerprints that the last releases marked and the components they kept are still there and the same (as far as the clone has their tags);
 * - `check-ci <commit>`: fails unless the CI of `main` passed for this commit (`main-ci.ts`); asks GitHub;
 * - `notes <tag> --image <name> ...`: prints the draft release notes for `<tag>`, also before the tag exists;
 * - `check-stage <folder> --core-version <version>`: fails unless a staged runtime tree holds the
 *   licence texts, a web bundle built as `<version>` (`staged-tree.ts`), the core's executable and the
 *   plugin host, but nothing of the Node core, in a few hundred plain files without links or `node_modules`
 *   (`staged-shape.ts`).
 */
const { positionals, values } = parseArgs({
  allowPositionals: true,
  options: {
    image: { type: "string", multiple: true },
    "core-version": { type: "string" },
  },
});
const [command, tag, sdkVersion] = positionals;

const COMMANDS = ["prepare", "prepare-sdk", "check-tag", "check-ci", "notes", "check-stage"];

if (tag === undefined || command === undefined || !COMMANDS.includes(command)) {
  console.error(
    "Usage: cli.ts prepare <tag> | prepare-sdk <name> <version> | check-tag <tag> | check-ci <commit> | notes <tag> [--image <name>]... | check-stage <folder> --core-version <version>",
  );
  process.exit(2);
}

if (command === "check-stage") {
  const coreVersion = values["core-version"];
  if (coreVersion === undefined) {
    console.error("check-stage needs --core-version <version>");
    process.exit(2);
  }
  const read = (path: string) => readFile(join(tag, path), "utf8").catch(() => undefined);
  const shape = await stagedShape(tag);
  const problems = [
    ...(await stagedTreeProblems(read, coreVersion)),
    ...(await entryProblems(tag, process.platform)),
    ...(await executableProblems(tag, process.platform)),
    ...shapeProblems(shape),
  ];
  if (problems.length > 0) {
    console.error(`${tag} may not ship:\n${problems.map((problem) => `- ${problem}`).join("\n")}`);
    process.exit(1);
  }
  console.log(
    `${tag} may ship: ${String(shape.files)} files, ${megabytes(shape.bytes)}, every licence text, web bundle built as ${coreVersion}`,
  );
} else if (command === "prepare") {
  await prepare(parsedTag(tag));
} else if (command === "prepare-sdk") {
  await prepareSdkVersion(tag, sdkVersion);
} else if (command === "check-ci") {
  await checkMainCi(tag);
} else if (command === "check-tag") {
  const { line, version } = parsedTag(tag);
  const changelog = CHANGELOG_FILES[line];
  const problem =
    releaseTagProblem(tag, {
      server: await readPackageVersion(VERSION_FILES.server),
      desktop: await readPackageVersion(VERSION_FILES.desktop),
    }) ??
    releaseSectionProblem(changelog, await readRepositoryFile(changelog), version) ??
    unmarkedApiProblem(tag, {
      "plugin API": await readFingerprintRelease("plugin", await readPluginApiVersion()),
      "HTTP API": await readFingerprintRelease("http", await readApiVersion()),
    }) ??
    (await lostFingerprints(tag));
  if (problem !== undefined) fail(problem);
  console.log(`${tag} matches its version and its changelog`);
} else {
  const current = parsedTag(tag);
  const changelog = CHANGELOG_FILES[current.line];
  const text = await readRepositoryFile(changelog);
  const problem = releaseSectionProblem(changelog, text, current.version);
  if (problem !== undefined) fail(problem);
  const product = current.line === "server" ? "fdash" : "fdash desktop";
  const notes = renderReleaseNotes({
    title: `${product} ${current.version.text}`,
    changes: versionSection(text, current.version) ?? "",
    apiVersion: await readApiVersion(),
    images: (values.image ?? []).map((image) => `${image}:${current.version.text}`),
    ...(current.line === "desktop" ? { coreVersion: await readPackageVersion(VERSION_FILES.server) } : {}),
  });
  process.stdout.write(notes);
}
