import {
  changelogProblems,
  changelogSections,
  hasEntries,
  releaseChangelog,
  UNRELEASED,
  versionSection,
} from "./changelog.ts";
import { compareVersions, HIGHEST_MAJOR_VERSION, type Version } from "./release-tag.ts";

/** A file that names the version of an SDK, and how it is written there. */
interface VersionPlace {
  readonly file: string;
  readonly text: (version: string) => string;
}

interface Sdk {
  readonly changelog: string;
  readonly places: readonly VersionPlace[];
}

const inPackage = (version: string) => `"version": "${version}"`;
const asDependency = (version: string) => `"@fdash-app/plugin-sdk": "^${version}"`;

/**
 * The SDKs for plugin authors (docs/releasing.md "SDKs"). Each has a version and a changelog of its own, apart from the
 * version of the plugin API it is made for (ADR-0020). `@fdash-app/contracts` is published with the TypeScript SDK at
 * the same version (ADR-0035).
 */
export const SDKS = {
  "plugin-sdk": {
    changelog: "packages/plugin-sdk/CHANGELOG.md",
    places: [
      { file: "packages/plugin-sdk/package.json", text: inPackage },
      { file: "packages/contracts/package.json", text: inPackage },
      { file: "docs/plugins.md", text: asDependency },
      { file: "templates/plugin/README.md", text: asDependency },
    ],
  },
  "fdash-plugin-sdk": {
    changelog: "packages/fdash-plugin-sdk/CHANGELOG.md",
    places: [
      { file: "packages/fdash-plugin-sdk/Cargo.toml", text: (version) => `\nversion = "${version}"\n` },
      {
        file: "plugins/Cargo.lock",
        text: (version) => `\nname = "fdash-plugin-sdk"\nversion = "${version}"\n`,
      },
    ],
  },
} as const satisfies Readonly<Record<string, Sdk>>;

export type SdkName = keyof typeof SDKS;

export const isSdkName = (name: string): name is SdkName => Object.hasOwn(SDKS, name);

/** The groups that break a plugin's build: they raise the middle number below 1.0, all others only the last. */
const BREAKING = ["Breaking changes", "Removed"];

const MADE_FOR = /^Made for plugin API (\d+\.\d+\.\d+)\.$/m;

/** What is wrong with the changelog of an SDK. `apiVersion` is that of the plugin API the SDK is made for now. */
export function sdkChangelogProblems(text: string, apiVersion: string): string[] {
  const unnamed = changelogSections(text)
    .filter(hasEntries)
    .flatMap(({ heading, body }) => {
      const named = MADE_FOR.exec(body)?.[1];
      if (named === undefined) return [`"${heading}" does not say "Made for plugin API <version>."`];
      return heading !== UNRELEASED || named === apiVersion
        ? []
        : [`"${heading}" names plugin API ${named}, but the SDK is made for ${apiVersion}`];
    });
  return [...changelogProblems(text, UNRELEASED), ...unnamed];
}

/** The changelog of an SDK with "Unreleased" turned into the section of `version`; throws when it may not be. */
export function releaseSdkChangelog(
  file: string,
  text: string,
  version: Version,
  now: { readonly version: Version; readonly apiVersion: string; readonly date: string },
): string {
  if (version.core[0] > HIGHEST_MAJOR_VERSION)
    throw new Error(
      `${version.text} is above ${HIGHEST_MAJOR_VERSION}.x: 1.0 comes only when the owner decides it`,
    );
  if (compareVersions(version, now.version) < 0)
    throw new Error(`${version.text} is older than ${now.version.text}, the version now`);
  if (versionSection(text, version) !== undefined)
    throw new Error(`${file} has a section for ${version.text} already`);
  const [problem] = sdkChangelogProblems(text, now.apiVersion);
  if (problem !== undefined) throw new Error(`${file}: ${problem}`);
  return releaseChangelog(file, text, version, now.date, BREAKING);
}

/** `text` of the file of a place with another version of the SDK, and nothing else changed. */
export function withSdkVersion(place: VersionPlace, text: string, from: string, to: string): string {
  if (!text.includes(place.text(from))) throw new Error(`${place.file} does not name the version ${from}`);
  return text.replace(place.text(from), () => place.text(to));
}
