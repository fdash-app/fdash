import { execFile } from "node:child_process";
import { appendFile, readFile } from "node:fs/promises";
import { join } from "node:path";
import { parseArgs, promisify } from "node:util";
import { parseTree } from "../../ci/src/content-hash.ts";
import { shipsAnotherContent } from "../../ci/src/ships.ts";
import { CHANGELOG_FILES, changelogProblems, versionSection } from "./changelog.ts";
import { findDevRun, publish } from "./github.ts";
import { changedComponentProblems, lostFingerprintProblems } from "./lost-fingerprints.ts";
import { packagesOfRun } from "./packages.ts";
import { prepareSdk } from "./prepare-sdk.ts";
import { lineProblem, raisedChangelog, readLines } from "./release-lines.ts";
import { renderReleaseNotes } from "./release-notes.ts";
import { missingTags, movingTags, orderProblem, type Versions } from "./release-plan.ts";
import {
  parseReleaseTag,
  type ReleaseLine,
  type ReleaseTag,
  releaseTag,
  releaseTagProblem,
  VERSION_FILES,
} from "./release-tag.ts";
import {
  fetchTags,
  listFiles,
  listTags,
  packagedVersions,
  readApiVersion,
  readFingerprintMarks,
  readKeptComponents,
  readPackageVersion,
  readRepositoryFile,
  resolveCommit,
  writePackageVersion,
  writeRepositoryFile,
} from "./repository.ts";
import { isSdkName, SDKS } from "./sdk-release.ts";
import { entryProblems, executableProblems, megabytes, shapeProblems, stagedShape } from "./staged-shape.ts";
import { stagedTreeProblems } from "./staged-tree.ts";
import { COPIES, withVersions } from "./version-copies.ts";

/** What a release marked as released or kept, or came out with, and is not there any more. */
async function lostFingerprints(release: string): Promise<readonly string[]> {
  const now = await readFingerprintMarks("HEAD");
  return [
    ...lostFingerprintProblems(release, await readFingerprintMarks(release), now),
    ...changedComponentProblems(
      release,
      await readKeptComponents(release),
      await readKeptComponents("HEAD"),
      now,
    ),
  ];
}

function fail(problem: string): never {
  console.error(problem);
  process.exit(1);
}

function parsedTag(tag: string): ReleaseTag {
  return parseReleaseTag(tag) ?? fail(`${tag} is not a release tag (v<semver> or desktop-v<semver>)`);
}

/** Raises the versions that a change since the last release needs, and closes the sections of what was released. */
async function raise(): Promise<void> {
  await fetchTags().catch((error: unknown) => {
    console.warn(
      `The tags of the server are not known, so a release since the last fetch is missed: ${String(error)}`,
    );
  });
  const lines = await readLines();
  const opened = lines.flatMap(({ released, coming }) =>
    released === undefined || coming.text === released.version.text ? [] : [released.tag],
  );
  for (const state of lines) {
    const { line, now, coming } = state;
    await writeRepositoryFile(CHANGELOG_FILES[line], await raisedChangelog(state));
    await writePackageVersion(coming.text, VERSION_FILES[line]);
    console.log(`${line}: ${now.text}${now.text === coming.text ? " stays" : ` becomes ${coming.text}`}`);
  }
  const versions = await packagedVersions("stable");
  for (const file of COPIES)
    await writeRepositoryFile(file, withVersions(await readRepositoryFile(file), versions));
  // The versions of the APIs that came out with these releases never change from now on.
  const guard = join(import.meta.dirname, "../../api-guard/src/cli.ts");
  for (const tag of opened)
    await promisify(execFile)(process.execPath, ["--conditions=@fdash-app/source", guard, "--released", tag]);
}

/** Turns "Unreleased" of an SDK into its version. */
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

/** Says what moving `main` to this commit releases, and fails when a version or a changelog does not say what it has to. */
async function check(): Promise<void> {
  const lines = await readLines();
  const versions: Versions = {
    server: await readPackageVersion(VERSION_FILES.server),
    desktop: await readPackageVersion(VERSION_FILES.desktop),
  };
  const tags = await listTags();
  const problems: string[] = [];
  for (const state of lines) {
    const { line, now, changelog, released } = state;
    const tag = releaseTag(line, now.text);
    const file = CHANGELOG_FILES[line];
    problems.push(...changelogProblems(changelog, "coming version").map((problem) => `${file}: ${problem}`));
    problems.push(
      ...[lineProblem(state), releaseTagProblem(tag, versions)].filter((each) => each !== undefined),
    );
    if (now.text === released?.version.text) continue;
    problems.push(...[orderProblem(parsedTag(tag), tags)].filter((each) => each !== undefined));
    if (released !== undefined) problems.push(...(await lostFingerprints(released.tag)));
  }
  if (problems.length > 0) fail([...new Set(problems)].map((problem) => `::error::${problem}`).join("\n"));
  const releases = missingTags(versions, tags).map(parsedTag);
  const said = releases.map(({ tag }) => tag).join(" and ");
  console.log(
    said === "" ? "Nothing changed since the last release" : `${said} can be released from this commit`,
  );
  await output(Object.fromEntries(releases.map(({ line, version }) => [line, version.text])));
}

/** Sets outputs of a step; outside a workflow it does nothing. */
async function output(values: Readonly<Record<string, string>>): Promise<void> {
  const file = process.env.GITHUB_OUTPUT;
  if (file === undefined) return;
  await appendFile(
    file,
    Object.entries(values)
      .map(([name, value]) => `${name}=${value}\n`)
      .join(""),
  );
}

/** Tells the run of a commit of `dev` what to package. `lastBeta` is the commit of the last beta, and empty before the first. */
async function packages(lastBeta: string, newest: string): Promise<void> {
  const tags = await listTags();
  const versions = await packagedVersions("stable");
  const unreleased = Object.fromEntries(
    missingTags(versions, tags)
      .map(parsedTag)
      .map(({ line, version }) => [line, version.text]),
  ) as Partial<Versions>;
  const betaVersions = await packagedVersions("beta");
  const filesOf = async (at: string) => parseTree(await listFiles(at));
  const now = await filesOf("HEAD");
  const before = lastBeta === "" ? undefined : await filesOf(lastBeta);
  const isNewest = (await resolveCommit("HEAD")) === newest;
  const betas: Partial<Record<ReleaseLine, string>> = {};
  for (const line of ["server", "desktop"] as const) {
    const isNew =
      before === undefined || shipsAnotherContent(before, now, line === "server" ? ["desktop"] : []);
    if (isNewest && isNew && unreleased[line] !== undefined) betas[line] = betaVersions[line];
  }
  const { server, desktop } = packagesOfRun(unreleased, betas);
  const why = isNewest ? `nothing that ships changed since ${lastBeta}` : `${newest} is newer`;
  const made = [...server, ...desktop].map(({ artifact }) => `- ${artifact}`).join("\n");
  console.log(`${made}\n\n${Object.keys(betas).length === 0 ? `No beta: ${why}.` : ""}`);
  await output({
    images: JSON.stringify(server),
    desktops: JSON.stringify(desktop),
    beta: betas.server ?? "",
  });
}

async function notes({ line, version }: ReleaseTag, images: readonly string[]): Promise<string> {
  const changelog = CHANGELOG_FILES[line];
  const text = await readRepositoryFile(changelog);
  const changes = versionSection(text, version) ?? fail(`${changelog} has no section for ${version.text}`);
  return renderReleaseNotes({
    title: `${line === "server" ? "fdash" : "fdash desktop"} ${version.text}`,
    changes,
    apiVersion: await readApiVersion(),
    images: images.map((image) => `${image}:${version.text}`),
    ...(line === "desktop" ? { coreVersion: await readPackageVersion(VERSION_FILES.server) } : {}),
  });
}

/**
 * Release tooling for the workflows `ci.yml` and `release.yml` and for who raises a version (docs/releasing.md). Plain Node with no
 * dependencies, so the workflows run it without installing the workspace; only `raise` needs it:
 *
 * - `raise`: after a release, or when a change needs more than the version now: raises the versions, opens their sections in the
 *   changelogs, dates those of what is released and marks the versions of the APIs that came out (`release-lines.ts`);
 * - `prepare-sdk <name> <version>`: does the same for an SDK of plugin authors (`sdk-release.ts`);
 * - `check`: says which lines a push of this commit to `main` releases, and fails when a version is not raised although something
 *   that ships changed, a changelog does not fit, or something is gone that a release marked or kept. In a workflow it sets the outputs
 *   `server` and `desktop` to the versions that are not released;
 * - `find-run [<tag>...]`: waits until CI passed for the push of this commit to `dev`, which has the files of these releases
 *   (`dev-run.ts`), and sets the output `run`;
 * - `packages --last-beta <commit> --newest <commit>`: what a run of `dev` packages, as outputs for `ci.yml` (`packages.ts`);
 * - `notes <tag> --image <name> ...`: prints the release notes for `<tag>`, also before the tag exists;
 * - `publish <tag> [<file>...] --image <name> ...`: makes the release on GitHub with its tag (`github-release.ts`);
 * - `moving-tags <version>`: prints the tags of the image that follow the newest version;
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
    "last-beta": { type: "string", default: "" },
    newest: { type: "string", default: "" },
  },
});
const [command, subject = "", ...rest] = positionals;
const images = values.image ?? [];

const WITHOUT_SUBJECT = ["check", "find-run", "packages", "raise"];
const COMMANDS = [...WITHOUT_SUBJECT, "prepare-sdk", "notes", "publish", "moving-tags", "check-stage"];

if (
  command === undefined ||
  !COMMANDS.includes(command) ||
  (subject === "" && !WITHOUT_SUBJECT.includes(command))
) {
  console.error(
    "Usage: cli.ts raise | check | prepare-sdk <name> <version> | find-run [<tag>]... | packages --last-beta <commit> --newest <commit> | notes <tag> [--image <name>]... | publish <tag> [<file>]... [--image <name>]... | moving-tags <version> | check-stage <folder> --core-version <version>",
  );
  process.exit(2);
}

if (command === "check-stage") {
  const coreVersion = values["core-version"];
  if (coreVersion === undefined) {
    console.error("check-stage needs --core-version <version>");
    process.exit(2);
  }
  const read = (path: string) => readFile(join(subject, path), "utf8").catch(() => undefined);
  const shape = await stagedShape(subject);
  const problems = [
    ...(await stagedTreeProblems(read, coreVersion)),
    ...(await entryProblems(subject, process.platform)),
    ...(await executableProblems(subject, process.platform)),
    ...shapeProblems(shape),
  ];
  if (problems.length > 0) {
    console.error(`${subject} may not ship:\n${problems.map((problem) => `- ${problem}`).join("\n")}`);
    process.exit(1);
  }
  console.log(
    `${subject} may ship: ${String(shape.files)} files, ${megabytes(shape.bytes)}, every licence text, web bundle built as ${coreVersion}`,
  );
} else if (command === "raise") {
  await raise();
} else if (command === "prepare-sdk") {
  await prepareSdkVersion(subject, rest[0]);
} else if (command === "check") {
  await check();
} else if (command === "find-run") {
  const releases = positionals.slice(1).map(parsedTag);
  const run = await findDevRun(releases).catch((error: unknown) => fail(`::error::${String(error)}`));
  console.log(`Taking the files of ${run.html_url}`);
  await output({ run: String(run.id) });
} else if (command === "packages") {
  await packages(values["last-beta"], values.newest);
} else if (command === "publish") {
  const release = parsedTag(subject);
  await publish(release, rest, await notes(release, images), await listTags());
} else if (command === "moving-tags") {
  console.log(movingTags(subject, await listTags()).join("\n"));
} else {
  process.stdout.write(await notes(parsedTag(subject), images));
}
