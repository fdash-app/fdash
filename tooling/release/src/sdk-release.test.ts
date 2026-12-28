import { describe, expect, it } from "vitest";
import { changelogSections, versionSection } from "./changelog.ts";
import { readSdkVersion } from "./prepare-sdk.ts";
import { parseVersion } from "./release-tag.ts";
import { readPluginApiVersion, readRepositoryFile } from "./repository.ts";
import {
  releaseSdkChangelog,
  SDKS,
  type SdkName,
  sdkChangelogProblems,
  withSdkVersion,
} from "./sdk-release.ts";

const NAMES = Object.keys(SDKS) as SdkName[];

function version(text: string) {
  const parsed = parseVersion(text);
  if (parsed === undefined) throw new Error(`not a version: ${text}`);
  return parsed;
}

const MADE_FOR = "Made for plugin API 0.6.3.";
const changelog = (group: string, intro = MADE_FOR) =>
  `# Changelog\n\nAbout it.\n\n## Unreleased\n\n${intro}\n\n### ${group}\n\n- One.\n`;
const prepare = (text: string, wanted: string, now = "0.6.3") =>
  releaseSdkChangelog("CHANGELOG.md", text, version(wanted), {
    version: version(now),
    apiVersion: "0.6.3",
    date: "2027-01-10",
  });

describe("the SDKs of the repository", () => {
  it.each(NAMES)("%s: has a well formed changelog for the plugin API it is made for", async (name) => {
    const text = await readRepositoryFile(SDKS[name].changelog);
    expect(sdkChangelogProblems(text, await readPluginApiVersion())).toEqual([]);
    // No version of either is published yet; from the first one on its section stands there.
    const isPublished = changelogSections(text).length > 1;
    if (isPublished) expect(versionSection(text, version(await readSdkVersion(name)))).toMatch(/^- \S/m);
  });

  it.each(NAMES)("%s: names one version everywhere", async (name) => {
    const now = await readSdkVersion(name);
    for (const place of SDKS[name].places)
      expect(await readRepositoryFile(place.file), place.file).toContain(place.text(now));
  });
});

describe("the changelog of an SDK", () => {
  it("names the plugin API in every section with changes, the current one under Unreleased", () => {
    expect(sdkChangelogProblems(changelog("Added"), "0.6.3")).toEqual([]);
    expect(sdkChangelogProblems("# Changelog\n\n## Unreleased\n", "0.6.3")).toEqual([]);
    expect(sdkChangelogProblems(changelog("Added", "Hello."), "0.6.3")).toEqual([
      '"Unreleased" does not say "Made for plugin API <version>."',
    ]);
    expect(sdkChangelogProblems(changelog("Added"), "0.6.4")).toEqual([
      '"Unreleased" names plugin API 0.6.3, but the SDK is made for 0.6.4',
    ]);
    // A released section keeps the version of its day.
    expect(sdkChangelogProblems(prepare(changelog("Added"), "0.6.4"), "0.7.0")).toEqual([]);
  });
});

describe("preparing a version of an SDK", () => {
  it("turns Unreleased into the version with its date", () => {
    expect(prepare(changelog("Added"), "0.6.4")).toBe(
      changelog("Added").replace("## Unreleased\n", "## Unreleased\n\n## 0.6.4 - 2027-01-10\n"),
    );
  });

  it("raises the middle number for what breaks a build and only the last for anything else", () => {
    for (const group of ["Added", "Changed", "Fixed"])
      expect(() => prepare(changelog(group), "0.6.4")).not.toThrow();
    for (const group of ["Breaking changes", "Removed"]) {
      expect(() => prepare(changelog(group), "0.6.4")).toThrow(`has "${group}" for it: raise the minor`);
      expect(() => prepare(changelog(group), "0.7.0")).not.toThrow();
    }
  });

  it("refuses 1.0, an older version and one that has its section", () => {
    expect(() => prepare(changelog("Added"), "1.0.0")).toThrow("only when the owner decides");
    expect(() => prepare(changelog("Added"), "0.6.2")).toThrow("older than 0.6.3");
    expect(() => prepare(prepare(changelog("Added"), "0.6.4"), "0.6.4", "0.6.4")).toThrow("already");
  });

  it("sets the version in a file and nothing else", () => {
    const [cargo, lock] = SDKS["fdash-plugin-sdk"].places;
    const manifest = '[package]\nversion = "0.6.3"\n\n[dependencies]\nx = { version = "0.6.3" }\n';
    expect(withSdkVersion(cargo, manifest, "0.6.3", "0.7.0")).toBe(
      manifest.replace('\nversion = "0.6.3"', '\nversion = "0.7.0"'),
    );
    expect(() => withSdkVersion(lock, manifest, "0.6.3", "0.7.0")).toThrow(
      "plugins/Cargo.lock does not name the version 0.6.3",
    );
  });
});
