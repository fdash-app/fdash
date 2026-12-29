import {
  compareVersions,
  parseReleaseTag,
  parseVersion,
  type ReleaseLine,
  type ReleaseTag,
  releaseTag,
  type Version,
} from "./release-tag.ts";

export type Versions = Readonly<Record<ReleaseLine, string>>;

/** The tags of the lines whose version is not released yet, because it has no tag. */
export const missingTags = (versions: Versions, tags: readonly string[]): readonly string[] =>
  (["server", "desktop"] as const)
    .map((line) => releaseTag(line, versions[line]))
    .filter((tag) => !tags.includes(tag));

const releasesOf = (line: ReleaseLine, tags: readonly string[]): readonly ReleaseTag[] =>
  tags.flatMap((tag) => parseReleaseTag(tag) ?? []).filter((release) => release.line === line);

/** Why a version may not follow those that are released; undefined when it may. */
export function orderProblem(
  { tag, line, version }: ReleaseTag,
  tags: readonly string[],
): string | undefined {
  const newer = releasesOf(line, tags).find((earlier) => compareVersions(earlier.version, version) >= 0);
  return newer === undefined ? undefined : `${tag} would come after ${newer.tag}: raise the version above it`;
}

/**
 * The tags of the image besides that of the version itself: `major.minor` and `latest`, each only while no newer
 * version has it. So publishing an older version again takes nothing back.
 */
export function movingTags(text: string, tags: readonly string[]): readonly string[] {
  const version = parseVersion(text);
  if (version === undefined || version.prerelease.length > 0)
    throw new Error(`${text} is no released version`);
  const newer = releasesOf("server", tags)
    .map((release) => release.version)
    .filter((other) => compareVersions(other, version) > 0);
  const minor = ({ core }: Version) => `${core[0]}.${core[1]}`;
  return [
    ...(newer.some((other) => minor(other) === minor(version)) ? [] : [minor(version)]),
    ...(newer.length > 0 ? [] : [LATEST]),
  ];
}

export const LATEST = "latest";
