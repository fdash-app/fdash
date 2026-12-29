import { describe, expect, it } from "vitest";
import {
  CHANGELOG_FILES,
  changelogProblems,
  changelogSections,
  linesAdded,
  openedChangelog,
  releaseChangelog,
  renamedOpenSection,
  versionSection,
} from "./changelog.ts";
import { parseVersion, VERSION_FILES } from "./release-tag.ts";
import { readPackageVersion, readRepositoryFile } from "./repository.ts";

const FILE = "CHANGELOG.md";

function version(text: string) {
  const parsed = parseVersion(text);
  if (parsed === undefined) throw new Error(`not a version: ${text}`);
  return parsed;
}

const RELEASED = "## 0.9.0 - 2026-12-25\n\nThe first release.\n\n### Added\n\n- Panels.\n";
const changelog = (unreleased: string, released = RELEASED) =>
  `# Changelog\n\nAbout it.\n\n## Unreleased\n${unreleased === "" ? "" : `\n${unreleased}\n`}\n${released}`;
const problems = (text: string) => changelogProblems(text, "Unreleased");

describe("the changelogs of the repository", () => {
  it.each(["server", "desktop"] as const)(
    "%s: is well formed and begins with the version of its line",
    async (line) => {
      const text = await readRepositoryFile(CHANGELOG_FILES[line]);
      expect(changelogProblems(text, "coming version")).toEqual([]);
      expect(changelogSections(text)[0]?.heading).toBe(await readPackageVersion(VERSION_FILES[line]));
    },
  );
});

describe("the form of a changelog", () => {
  it("has Unreleased first, then the versions with their dates, the newest first", () => {
    expect(problems(changelog(""))).toEqual([]);
    expect(problems(`# Changelog\n\n${RELEASED}`)).toEqual(['The first section must be "Unreleased"']);
    for (const heading of ["0.9.0", "0.9 - 2026-12-25", "0.9.0 - 2026-02-30", "0.9.0 (2026-12-25)"])
      expect(problems(changelog("", `## ${heading}\n\n- One.\n`))).toEqual([
        `"${heading}" is not "<version> - <year>-<month>-<day>"`,
      ]);
    const older = `${RELEASED}\n## 0.10.0 - 2027-01-10\n\n- One.\n`;
    expect(problems(changelog("", older))).toEqual([
      "0.10.0 must stand above 0.9.0, the newest version first",
    ]);
  });

  it("has the known groups in their order, none of them empty, breaking changes first", () => {
    const groups = (...names: string[]) => names.map((name) => `### ${name}\n\n- One.`).join("\n\n");
    const every = groups("Breaking changes", "Added", "Changed", "Fixed", "Removed");
    expect(problems(changelog(every))).toEqual([]);
    for (const wrong of [groups("Added", "Breaking changes"), groups("Added", "Added"), groups("News")])
      expect(problems(changelog(wrong))).toEqual([
        '"Unreleased" may have only the groups Breaking changes, Added, Changed, Fixed, Removed, in this order',
      ]);
    expect(problems(changelog("### Added\n\n### Fixed\n\n- One."))).toEqual([
      '"Unreleased" has nothing under "Added"',
    ]);
  });

  it("has only links that work in the release notes too", () => {
    expect(problems(changelog("- [Here](https://example.com)."))).toEqual([]);
    expect(problems(changelog("- [Here](docs/a.md)."))).toEqual([
      '"Unreleased" has a link that is not a full address',
    ]);
  });
});

describe("the changelog of a line", () => {
  const FIRST = "# Changelog\n\nAbout it.";
  const OUT = "### Fixed\n\n- One\n  and more.\n- Two.";
  const of = (...sections: string[]) => `${[FIRST, ...sections].join("\n\n")}\n`;

  it("begins with the coming version, the only one without a date", () => {
    const wrong = (text: string) => changelogProblems(text, "coming version");
    expect(wrong(of("## 0.10.0", RELEASED.trim()))).toEqual([]);
    expect(wrong(of(`## 0.10.0\n\n${OUT}`, RELEASED.trim()))).toEqual([]);
    const expected = "The first section must be the coming version, without a date";
    expect(wrong(of(RELEASED.trim()))).toEqual([expected]);
    expect(wrong(changelog(""))).toEqual([expected]);
    expect(wrong(of("## 0.10.0", "## 0.9.0"))).toEqual(['"0.9.0" is not "<version> - <year>-<month>-<day>"']);
    expect(wrong(of("## 0.9.0", RELEASED.trim()))).toEqual([
      "0.9.0 must stand above 0.9.0, the newest version first",
    ]);
  });

  it("gets a section for the next version, and the last one its date", () => {
    const text = of(`## 0.9.1\n\n${OUT}`, RELEASED.trim());
    const opened = openedChangelog(text, version("0.9.2"), OUT, "2027-01-10");
    expect(opened).toBe(of("## 0.9.2", `## 0.9.1 - 2027-01-10\n\n${OUT}`, RELEASED.trim()));
    expect(changelogProblems(opened, "coming version")).toEqual([]);
  });

  it("takes to the next version what was added to a released one", () => {
    const now = "### Added\n\n- New.\n\n### Fixed\n\n- One\n  and more.\n- Two.\n- Three.";
    expect(linesAdded(now, OUT)).toBe("### Added\n\n- New.\n\n### Fixed\n\n- Three.");
    expect(linesAdded(OUT, OUT)).toBe("");
    // The same words in another group say something else.
    expect(linesAdded("### Changed\n\n- Two.", OUT)).toBe("### Changed\n\n- Two.");
    expect(openedChangelog(of(`## 0.9.1\n\n${now}`), version("0.10.0"), OUT, "2027-01-10")).toBe(
      of(`## 0.10.0\n\n${linesAdded(now, OUT)}`, `## 0.9.1 - 2027-01-10\n\n${OUT}`),
    );
  });

  it("keeps the lines when the version rises further", () => {
    const text = of(`## 0.9.1\n\n${OUT}`, RELEASED.trim());
    expect(renamedOpenSection(text, version("0.10.0"))).toBe(text.replace("## 0.9.1", "## 0.10.0"));
    expect(renamedOpenSection(text, version("0.9.1"))).toBe(text);
  });
});

describe("preparing the version of an SDK", () => {
  const prepare = (text: string, wanted: string) =>
    releaseChangelog(FILE, text, version(wanted), "2027-01-10", ["Added"]);

  it("turns Unreleased into the version with its date and leaves an empty Unreleased above", () => {
    const text = changelog("### Fixed\n\n- One\n  and more.");
    const changed = prepare(text, "0.9.1");
    expect(changed).toBe(
      changelog("", `## 0.9.1 - 2027-01-10\n\n### Fixed\n\n- One\n  and more.\n\n${RELEASED}`),
    );
    expect(problems(changed)).toEqual([]);
    expect(versionSection(changed, version("0.9.1"))).toBe("### Fixed\n\n- One\n  and more.");
  });

  it("gives a version that was prepared before the new date and changes nothing else", () => {
    expect(prepare(changelog(""), "0.9.0")).toBe(changelog("").replace("2026-12-25", "2027-01-10"));
  });

  it("refuses what says nothing, is out already or needs more", () => {
    expect(() => prepare(changelog(""), "0.9.1")).toThrow("says nothing about 0.9.1");
    expect(() => prepare(changelog("### Added\n\n- One."), "0.9.1")).toThrow("raise the minor");
    expect(() => prepare(changelog("### Fixed\n\n- One."), "0.8.1")).toThrow("newest version first");
    expect(() => prepare(changelog("### Fixed\n\n- One."), "0.9.0")).toThrow("belong into its section");
  });
});
