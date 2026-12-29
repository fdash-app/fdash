import { LATEST, movingTags } from "./release-plan.ts";
import type { ReleaseTag } from "./release-tag.ts";

/** A tag and a release as the API of GitHub lists them, as far as they are read here. */
export interface TagRef {
  readonly ref: string;
  readonly object: { readonly sha: string };
}
export interface ListedRelease {
  readonly tag_name: string;
  readonly draft: boolean;
}

/**
 * What is left to do for a release: nothing when an earlier try of the same run made it. One that belongs to another
 * commit is never moved or replaced.
 */
export function releaseState(
  tag: string,
  commit: string,
  refs: readonly TagRef[],
  releases: readonly ListedRelease[],
): "missing" | "done" {
  // GitHub finds refs by their beginning: `v0.9.1` finds `v0.9.10` too.
  const tagged = refs.find(({ ref }) => ref === `refs/tags/${tag}`)?.object.sha;
  if (tagged !== undefined && tagged !== commit)
    throw new Error(
      `${tag} exists already for ${tagged}: a released version never changes, so raise the version`,
    );
  return releases.some(({ tag_name, draft }) => tag_name === tag && !draft) ? "done" : "missing";
}

/** The packages of a desktop release, by the end of their names. A release has all of them or does not appear. */
const DESKTOP_PACKAGES = [".AppImage", ".deb", ".exe"];

/** Why these files are not those of the release; undefined when they are. */
export function filesProblem(
  { tag, line, version }: ReleaseTag,
  files: readonly string[],
): string | undefined {
  const names = files.map((file) => file.slice(Math.max(file.lastIndexOf("/"), file.lastIndexOf("\\")) + 1));
  const expected = line === "desktop" ? DESKTOP_PACKAGES : [];
  const isExpected =
    names.length === expected.length &&
    expected.every((end) =>
      names.some((name) => name.startsWith(`fdash-desktop-${version.text}-core-`) && name.endsWith(end)),
    );
  if (isExpected) return undefined;
  return `${tag} needs ${expected.length === 0 ? "no files" : `one file each of ${expected.join(", ")}`} of its version, not: ${names.join(", ") || "none"}`;
}

/**
 * The arguments for `gh release create`. GitHub makes the tag together with the release, and gh uploads the files before it
 * makes the release visible, so nobody sees a part of it.
 */
export function releaseArguments(
  { tag, line, version }: ReleaseTag,
  commit: string,
  notes: string,
  tags: readonly string[],
  files: readonly string[],
): readonly string[] {
  return [
    ...["release", "create", tag, "--target", commit],
    ...["--title", line === "server" ? `fdash ${version.text}` : `fdash desktop ${version.text} (preview)`],
    ...["--notes", notes],
    line === "desktop"
      ? "--prerelease"
      : `--latest=${String(movingTags(version.text, tags).includes(LATEST))}`,
    ...files,
  ];
}
