import { compareVersions, parseVersion, type ReleaseLine, type Version } from "./release-tag.ts";

/**
 * The changelogs, one per release line (owner decision 2026-12-25, docs/releasing.md "Changelog"): written by hand for
 * users in the style of Keep a Changelog, one section per version. The first one is that of the coming version and has no date yet
 * (owner decision 2026-12-29). The release notes are the section of the version. Those of the SDKs have the same form, but begin with
 * "Unreleased" (`sdk-release.ts`).
 */
export const CHANGELOG_FILES: Readonly<Record<ReleaseLine, string>> = {
  server: "CHANGELOG.md",
  desktop: "apps/desktop/CHANGELOG.md",
};

export const UNRELEASED = "Unreleased";

/** The groups of a section in their order. */
const GROUPS = ["Breaking changes", "Added", "Changed", "Fixed", "Removed"];

interface Section {
  /** "<version> - <date>"; of the first one "<version>" or "Unreleased". */
  readonly heading: string;
  readonly version: Version | undefined;
  /** The lines below the heading, without blank ones around them. */
  readonly body: string;
}

interface Changelog {
  /** The text before the first section. */
  readonly intro: string;
  readonly sections: readonly Section[];
}

const VERSION_HEADING = /^(\S+)(?: - (\d{4}-\d{2}-\d{2}))?$/;

function isDate(text: string): boolean {
  const time = Date.parse(`${text}T00:00:00Z`);
  return !Number.isNaN(time) && new Date(time).toISOString().startsWith(text);
}

function versionOf(heading: string): Version | undefined {
  const [, version, date] = VERSION_HEADING.exec(heading) ?? [];
  return version === undefined || (date !== undefined && !isDate(date)) ? undefined : parseVersion(version);
}

function parseChangelog(text: string): Changelog {
  const [intro = "", ...parts] = text.replaceAll("\r\n", "\n").split(/^## /m);
  const sections = parts.map((part) => {
    const [heading = "", ...lines] = part.split("\n");
    return { heading, version: versionOf(heading), body: lines.join("\n").trim() };
  });
  return { intro: intro.trim(), sections };
}

/** The sections of a changelog, "Unreleased" among them. */
export const changelogSections = (text: string): readonly Section[] => parseChangelog(text).sections;

export const hasEntries = (section: Section): boolean => /^- \S/m.test(section.body);

/** The groups in the text of a section. */
export const groupsIn = (body: string): readonly string[] =>
  [...body.matchAll(/^### (.*)$/gm)].map(([, group = ""]) => group);

function sectionProblems({ heading, body }: Section): string[] {
  const groups = body.split(/^### /m).slice(1);
  const known = groupsIn(body).map((group) => GROUPS.indexOf(group));
  const inOrder = known.every((place, index) => place > (known[index - 1] ?? -1));
  return [
    ...(inOrder ? [] : [`"${heading}" may have only the groups ${GROUPS.join(", ")}, in this order`]),
    ...groups
      .filter((group) => !/^- \S/m.test(group))
      .map((group) => `"${heading}" has nothing under "${group.split("\n")[0] ?? ""}"`),
    // The release page shows the section without the repository around it.
    ...(/\]\((?!https?:)/.test(body) ? [`"${heading}" has a link that is not a full address`] : []),
  ];
}

/** What is wrong with the form of a changelog, which begins with a section "Unreleased" or with that of the coming version. */
export function changelogProblems(text: string, open: typeof UNRELEASED | "coming version"): string[] {
  const { sections } = parseChangelog(text);
  const [first, ...released] = sections;
  const isOpen =
    open === UNRELEASED ? first?.heading === UNRELEASED : first?.version?.text === first?.heading;
  const problems = isOpen
    ? []
    : [`The first section must be ${open === UNRELEASED ? `"${open}"` : `the ${open}, without a date`}`];
  for (const [index, { heading, version }] of released.entries()) {
    const newer = sections[index]?.version;
    if (version === undefined || heading === version.text)
      problems.push(`"${heading}" is not "<version> - <year>-<month>-<day>"`);
    else if (newer !== undefined && compareVersions(newer, version) <= 0)
      problems.push(`${version.text} must stand above ${newer.text}, the newest version first`);
  }
  return [...problems, ...sections.flatMap(sectionProblems)];
}

function sectionOf(changelog: Changelog, version: Version): Section | undefined {
  return changelog.sections.find((section) => section.version?.text === version.text);
}

/** The text a version has in the changelog, for its release notes. */
export function versionSection(text: string, version: Version): string | undefined {
  return sectionOf(parseChangelog(text), version)?.body;
}

const written = (intro: string, sections: readonly Pick<Section, "heading" | "body">[]): string => {
  const parts = sections.map(({ heading, body }) => [`## ${heading}`, body].filter((part) => part !== ""));
  return `${[intro, ...parts.flat()].join("\n\n")}\n`;
};

/** The entries of a section by their group; a text without a group stands under "". */
const entriesIn = (body: string): readonly (readonly [group: string, entries: readonly string[]])[] =>
  `\n${body}`.split(/\n### /).map((part, index) => {
    const [group = "", ...lines] = index === 0 ? ["", part] : part.split("\n");
    const entries = lines
      .join("\n")
      .split(/^(?=- )/m)
      .map((entry) => entry.trim());
    return [group, entries.filter((entry) => entry !== "")];
  });

/** What a section says that it did not say `before`, in its groups. */
export function linesAdded(body: string, before: string): string {
  const known = new Set(
    entriesIn(before).flatMap(([group, entries]) => entries.map((entry) => `${group}\n${entry}`)),
  );
  return entriesIn(body)
    .map(([group, entries]) => [group, entries.filter((entry) => !known.has(`${group}\n${entry}`))] as const)
    .filter(([, entries]) => entries.length > 0)
    .map(([group, entries]) => [...(group === "" ? [] : [`### ${group}`]), entries.join("\n")].join("\n\n"))
    .join("\n\n");
}

/** The changelog with its first section under the number `version`. */
export function renamedOpenSection(text: string, version: Version): string {
  const { intro, sections } = parseChangelog(text);
  const [open, ...others] = sections;
  return written(intro, [{ heading: version.text, body: open?.body ?? "" }, ...others]);
}

/**
 * The changelog after a release, whose section is still the first one: that gets its date and the text it was released with, and
 * whatever was added to it since then goes into a new section above.
 */
export function openedChangelog(text: string, version: Version, released: string, date: string): string {
  const { intro, sections } = parseChangelog(text);
  const [last, ...others] = sections;
  if (last?.version === undefined) throw new Error("The changelog does not begin with a released version");
  return written(intro, [
    { heading: version.text, body: linesAdded(last.body, released) },
    { heading: `${last.version.text} - ${date}`, body: released },
    ...others,
  ]);
}

/** Why the version of an SDK may not have this changelog; undefined when it may. `needMinor`: groups no patch may have. */
function releaseSectionProblem(
  file: string,
  text: string,
  version: Version,
  needMinor: readonly string[],
): string | undefined {
  const [problem] = changelogProblems(text, UNRELEASED);
  if (problem !== undefined) return `${file}: ${problem}`;
  const changelog = parseChangelog(text);
  const section = sectionOf(changelog, version);
  if (section === undefined) return `${file} has no section for ${version.text}: prepare it first`;
  if (!hasEntries(section)) return `${file} says nothing about ${version.text}`;
  if (changelog.sections.some((other) => other.heading === UNRELEASED && hasEntries(other)))
    return `${file} still has changes under "${UNRELEASED}": they ship with ${version.text}, so they belong into its section`;
  const more = groupsIn(section.body).filter((group) => needMinor.includes(group));
  if (version.core[2] > 0 && more.length > 0)
    return `${version.text} raises only the patch, but ${file} has "${more.join('", "')}" for it: raise the minor`;
  return undefined;
}

/**
 * The changelog with the section "Unreleased" turned into that of `version`. A version that has a section already
 * (prepared earlier and not released) only gets the new date.
 */
export function releaseChangelog(
  file: string,
  text: string,
  version: Version,
  date: string,
  needMinor: readonly string[],
): string {
  const { intro, sections } = parseChangelog(text);
  const heading = `${version.text} - ${date}`;
  const empty: Section = { heading: UNRELEASED, version: undefined, body: "" };
  const [unreleased = empty, ...released] = sections;
  const next = released.some((section) => section.version?.text === version.text)
    ? sections.map((section) => (section.version?.text === version.text ? { ...section, heading } : section))
    : [empty, { heading, version, body: unreleased.body }, ...released];
  const changed = written(intro, next);
  const problem = releaseSectionProblem(file, changed, version, needMinor);
  if (problem !== undefined) throw new Error(problem);
  return changed;
}
