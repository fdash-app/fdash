import { execFile } from "node:child_process";
import { copyFile, mkdtemp, readFile, rm, stat, utimes, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";
import type { FingerprintMarks, KeptComponents } from "./lost-fingerprints.ts";
import { withoutRepository } from "./own-repository.ts";
import { type ReleaseLine, releaseTag, VERSION_FILES } from "./release-tag.ts";

/** The repository root, from this file's location (`tooling/release/src`). */
const REPOSITORY_ROOT = join(import.meta.dirname, "..", "..", "..");

/** Where the API version is declared (ADR-0015); read as text so this tool needs no install. */
const API_VERSION_FILE = "packages/contracts/src/versioning.ts";

const run = promisify(execFile);

/** The release version of the server line: `version` in the root `package.json`. */
export async function readPackageVersion(file = "package.json", root = REPOSITORY_ROOT): Promise<string> {
  return versionIn(file, await readFile(join(root, file), "utf8"));
}

function versionIn(file: string, text: string): string {
  const parsed: unknown = JSON.parse(text);
  if (
    typeof parsed !== "object" ||
    parsed === null ||
    !("version" in parsed) ||
    typeof parsed.version !== "string"
  )
    throw new Error(`${file} has no version`);
  return parsed.version;
}

/** Sets `version` in a `package.json` and leaves the rest of its text as it is. */
export async function writePackageVersion(
  version: string,
  file: string,
  root = REPOSITORY_ROOT,
): Promise<void> {
  const current = await readPackageVersion(file, root);
  const text = await readFile(join(root, file), "utf8");
  await writeFile(join(root, file), text.replace(`"version": "${current}"`, `"version": "${version}"`));
}

export const readRepositoryFile = (file: string, root = REPOSITORY_ROOT): Promise<string> =>
  readFile(join(root, file), "utf8");

export const writeRepositoryFile = (file: string, text: string, root = REPOSITORY_ROOT): Promise<void> =>
  writeFile(join(root, file), text);

export function apiVersionIn(source: string): string | undefined {
  return /^export const API_VERSION = "([^"]+)";$/m.exec(source)?.[1];
}

export async function readApiVersion(root = REPOSITORY_ROOT): Promise<string> {
  const version = apiVersionIn(await readFile(join(root, API_VERSION_FILE), "utf8"));
  if (version === undefined) throw new Error(`No API_VERSION in ${API_VERSION_FILE}`);
  return version;
}

/** Where the version of the plugin API is declared (ADR-0020). */
const PLUGIN_API_VERSION_FILE = "packages/contracts/src/generated/plugin-runtime-methods.ts";

export async function readPluginApiVersion(root = REPOSITORY_ROOT): Promise<string> {
  const source = await readFile(join(root, PLUGIN_API_VERSION_FILE), "utf8");
  const version = /^export const PLUGIN_API_VERSION = "([^"]+)";$/m.exec(source)?.[1];
  if (version === undefined) throw new Error(`No PLUGIN_API_VERSION in ${PLUGIN_API_VERSION_FILE}`);
  return version;
}

/** Holds the fingerprints of the APIs (ADR-0048): `<api>/<line>/<version>.json`. */
const FINGERPRINTS = "packages/contracts/api";

function releasedIn(file: string, text: string): string | null {
  const parsed: unknown = JSON.parse(text);
  if (typeof parsed !== "object" || parsed === null || !("released" in parsed))
    throw new Error(`${file} does not say whether it is released`);
  return typeof parsed.released === "string" ? parsed.released : null;
}

/** The fingerprints as they are at a tag or commit; none at one from before them. */
export async function readFingerprintMarks(at: string, root = REPOSITORY_ROOT): Promise<FingerprintMarks> {
  const listed = await git(["ls-tree", "-r", "--name-only", at, "--", FINGERPRINTS], root);
  const files = listed.split("\n").filter((file) => /\/\d+\.\d+\.\d+\.json$/.test(file));
  const marks = files.map(async (file) => [
    file,
    releasedIn(file, await git(["show", `${at}:${file}`], root)),
  ]);
  return Object.fromEntries(await Promise.all(marks)) as FingerprintMarks;
}

/** The components and the sample screens kept beside the fingerprints as they are at a tag or commit. */
export async function readKeptComponents(at: string, root = REPOSITORY_ROOT): Promise<KeptComponents> {
  const listed = await git(["ls-tree", "-r", at, "--", FINGERPRINTS], root);
  // `100644 blob <hash><tab><path>`
  const files = listed.matchAll(/^\d+ blob ([0-9a-f]+)\t(.+\.(?:wasm|js))$/gm);
  return Object.fromEntries([...files].map(([, hash = "", path = ""]) => [path, hash]));
}

/** The release that the committed fingerprint of an API's version names (ADR-0048); `null` while none has it. */
export async function readFingerprintRelease(
  api: "plugin" | "http",
  version: string,
  root = REPOSITORY_ROOT,
): Promise<string | null> {
  const [major, minor] = version.split(".");
  const line = major === "0" ? `0.${minor ?? ""}` : (major ?? "");
  const file = `${FINGERPRINTS}/${api}/${line}/${version}.json`;
  return releasedIn(file, await readFile(join(root, file), "utf8"));
}

async function git(
  args: readonly string[],
  root: string,
  variables: Readonly<Record<string, string>> = {},
): Promise<string> {
  const env = { ...withoutRepository(process.env), ...variables };
  const { stdout } = await run("git", [...args], { cwd: root, env, maxBuffer: 64 * 1024 * 1024 });
  return stdout;
}

/** The tags of the commits that the current one is made on, its own among them. */
export async function listEarlierTags(root = REPOSITORY_ROOT): Promise<string[]> {
  return (await git(["tag", "--merged", "HEAD"], root)).split("\n").filter((tag) => tag !== "");
}

/** A file as it was at a tag or commit. */
export const readFileAt = (at: string, file: string, root = REPOSITORY_ROOT): Promise<string> =>
  git(["show", `${at}:${file}`], root);

/** The files of a tag, a commit or a tree as git lists them, for `parseTree` of tooling/ci. */
export const listFiles = (at: string, root = REPOSITORY_ROOT): Promise<string> =>
  git(["ls-tree", "-r", "-z", at], root);

/** The day of the tag in UTC; of one that GitHub made with a release, that is the day of the commit. */
export const dateOfTag = async (tag: string, root = REPOSITORY_ROOT): Promise<string> => {
  const seconds = await git(["for-each-ref", "--format=%(creatordate:unix)", `refs/tags/${tag}`], root);
  return new Date(Number(seconds) * 1000).toISOString().slice(0, 10);
};

/** The working tree as a tree of git, also what is not committed. The index stays as it is. */
export async function snapshot(root = REPOSITORY_ROOT): Promise<string> {
  const folder = await mkdtemp(join(tmpdir(), "fdash-release-"));
  try {
    const index = join(folder, "index");
    const own = (await git(["rev-parse", "--path-format=absolute", "--git-path", "index"], root)).trim();
    // With its time: git reads a file again that changed in the second of the index, and else goes by time and length.
    const second = Math.floor((await stat(own)).mtimeMs / 1000);
    await copyFile(own, index);
    await utimes(index, second, second);
    await git(["add", "--all"], root, { GIT_INDEX_FILE: index });
    return (await git(["write-tree"], root, { GIT_INDEX_FILE: index })).trim();
  } finally {
    await rm(folder, { recursive: true, force: true });
  }
}

export const resolveCommit = async (at: string, root = REPOSITORY_ROOT): Promise<string> =>
  (await git(["rev-parse", at], root)).trim();

/** Takes the tags of the server, without which a release that was made there is not known here. */
export const fetchTags = (root = REPOSITORY_ROOT) => git(["fetch", "--quiet", "--tags", "origin"], root);

/**
 * The version of a beta of the current commit, `0.15.0-beta.12`: the number counts the commits from the one that set the version of the
 * line, which is 1. It follows the first parents, so a merge is one commit. One commit always has the same version and no two
 * commits share one, without anything being kept. A line without a change since its release has no beta but that release.
 */
async function readBetaVersion(line: ReleaseLine, root: string): Promise<string> {
  const lines = async (...args: string[]) =>
    (await git(["log", "--first-parent", "--format=%H", ...args], root))
      .split("\n")
      .filter((each) => each !== "");
  const versionAt = async (commit: string) =>
    versionIn(VERSION_FILES[line], await readFileAt(commit, VERSION_FILES[line], root));
  const current = await versionAt("HEAD");
  // Not one of this very commit: the jobs of its run have to name the same beta while it is being released.
  const before = await git(["tag", "--merged", "HEAD", "--no-contains", "HEAD"], root);
  if (before.split("\n").includes(releaseTag(line, current))) return current;
  let setBy = "HEAD";
  for (const commit of await lines("--", VERSION_FILES[line])) {
    if ((await versionAt(commit)) !== current) break;
    setBy = commit;
  }
  return `${current}-beta.${(await lines(`${setBy}..HEAD`)).length + 1}`;
}

/** The versions that the core and the desktop app of a package name: those of the lines, or a beta's. */
export async function packagedVersions(
  channel: "stable" | "beta",
  root = REPOSITORY_ROOT,
): Promise<Readonly<Record<ReleaseLine, string>>> {
  const read = (line: ReleaseLine) =>
    channel === "stable" ? readPackageVersion(VERSION_FILES[line], root) : readBetaVersion(line, root);
  return { server: await read("server"), desktop: await read("desktop") };
}

export async function listTags(root = REPOSITORY_ROOT): Promise<string[]> {
  return (await git(["tag", "--list"], root)).split("\n").filter((tag) => tag !== "");
}
