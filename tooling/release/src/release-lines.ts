import { parseTree } from "../../ci/src/content-hash.ts";
import { shipsAnotherContent } from "../../ci/src/ships.ts";
import {
  CHANGELOG_FILES,
  changelogSections,
  groupsIn,
  linesAdded,
  openedChangelog,
  renamedOpenSection,
  versionSection,
} from "./changelog.ts";
import { comingVersion, highest, levelOf } from "./coming-version.ts";
import { lastReleases } from "./lost-fingerprints.ts";
import {
  parseReleaseTag,
  parseVersion,
  type ReleaseLine,
  VERSION_FILES,
  type Version,
} from "./release-tag.ts";
import {
  dateOfTag,
  listEarlierTags,
  listFiles,
  readFileAt,
  readPackageVersion,
  readRepositoryFile,
  snapshot,
} from "./repository.ts";

/** Where a line stands between its last release and the next one. */
export interface LineState {
  readonly line: ReleaseLine;
  /** Of its package.json. */
  readonly now: Version;
  /** What package.json and the changelog have to say; the released version while nothing changed since. */
  readonly coming: Version;
  readonly changelog: string;
  /** Its last release among the commits before this one; undefined before the first. */
  readonly released:
    | { readonly tag: string; readonly version: Version; readonly section: string }
    | undefined;
}

/** Reads both lines as they are in the working tree. */
export async function readLines(root?: string): Promise<readonly LineState[]> {
  const tags = lastReleases(await listEarlierTags(root)).flatMap((tag) => parseReleaseTag(tag) ?? []);
  const filesOf = async (at: string) => parseTree(await listFiles(at, root));
  const tree = await filesOf(await snapshot(root));
  const read = async (line: ReleaseLine) => {
    const file = CHANGELOG_FILES[line];
    const changelog = await readRepositoryFile(file, root);
    const written = await readPackageVersion(VERSION_FILES[line], root);
    const now = parseVersion(written);
    if (now === undefined) throw new Error(`${VERSION_FILES[line]}: ${written} is no version`);
    const last = tags.find((release) => release.line === line);
    if (last === undefined) return { state: { line, now, coming: now, changelog, released: undefined } };
    const section = versionSection(await readFileAt(last.tag, file, root), last.version) ?? "";
    const top = changelogSections(changelog)[0];
    // Until the next version is raised the first section is still that of the release.
    const added =
      top?.version?.text === last.version.text ? linesAdded(top.body, section) : (top?.body ?? "");
    const isChanged =
      added !== "" ||
      shipsAnotherContent(await filesOf(last.tag), tree, line === "server" ? ["desktop"] : []);
    return {
      state: { line, now, coming: now, changelog, released: { ...last, section } },
      change: isChanged || now.text !== last.version.text ? levelOf(groupsIn(added)) : undefined,
    };
  };
  const server = await read("server");
  const desktop = await read("desktop");
  const withComing = (
    { state }: typeof server,
    levels: readonly (ReturnType<typeof levelOf> | undefined)[],
  ): LineState => {
    const changes = levels.filter((level) => level !== undefined);
    return state.released === undefined || changes.length === 0
      ? state
      : { ...state, coming: comingVersion(state.released.version, state.now, highest(...changes)) };
  };
  const core = withComing(server, [server.change]);
  const isChanged = desktop.change !== undefined || core.coming.text !== core.now.text;
  // It has fdash inside, so what is new there is new here.
  return [core, withComing(desktop, isChanged ? [desktop.change, server.change] : [])];
}

const RAISE = "run pnpm release:raise and commit what it writes";

/** Why the files of a line do not say what they have to; undefined when they do. */
export function lineProblem({ line, now, coming, changelog, released }: LineState): string | undefined {
  const file = CHANGELOG_FILES[line];
  if (released !== undefined && (versionSection(changelog, released.version) ?? "") !== released.section)
    return now.text === released.version.text
      ? `${file}: the section of ${now.text} has changed, but ${released.tag} is out with it. New lines belong to the next version: ${RAISE}`
      : `${file}: the section of ${released.version.text} is not the one that ${released.tag} has, and what is released never changes: take it back`;
  if (now.text !== coming.text)
    return `${VERSION_FILES[line]} says ${now.text}, but after what changed since ${released?.tag ?? "the beginning"} it has to be ${coming.text}: ${RAISE}`;
  const top = changelogSections(changelog)[0];
  return top?.version?.text === now.text
    ? undefined
    : `${file} begins with "${top?.heading ?? ""}" and ${VERSION_FILES[line]} says ${now.text}: ${RAISE}`;
}

/** The changelog of a line with a section for the coming version on top. */
export async function raisedChangelog(state: LineState, root?: string): Promise<string> {
  const { changelog, coming, released } = state;
  const top = changelogSections(changelog)[0];
  if (released === undefined || top?.version?.text !== released.version.text)
    return renamedOpenSection(changelog, coming);
  if (coming.text === released.version.text) return changelog;
  return openedChangelog(changelog, coming, released.section, await dateOfTag(released.tag, root));
}
