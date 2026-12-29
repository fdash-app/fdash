import { compareVersions, type Version } from "./release-tag.ts";

/** How much a change matters to who uses fdash. */
export type Level = "patch" | "minor" | "major";
const LEVELS: readonly Level[] = ["patch", "minor", "major"];

export const highest = (...levels: readonly Level[]): Level =>
  levels.reduce((a, b) => (LEVELS.indexOf(a) >= LEVELS.indexOf(b) ? a : b), "patch");

/**
 * What a section of the changelog needs, by its groups. The one place that says what is a fix, a feature and a breaking change:
 * something that finds breaking changes on its own would have its say here.
 */
export function levelOf(groups: readonly string[]): Level {
  if (groups.some((group) => ["Breaking changes", "Removed"].includes(group))) return "major";
  return groups.some((group) => group !== "Fixed") ? "minor" : "patch";
}

/** The version raised once. Below 1.0 a breaking change raises the minor, too, so 1.0.0 never comes by itself. */
export function raised({ core: [major, minor, patch] }: Version, level: Level): Version {
  const core =
    level === "patch"
      ? ([major, minor, patch + 1] as const)
      : level === "minor" || major === 0
        ? ([major, minor + 1, 0] as const)
        : ([major + 1, 0, 0] as const);
  return { text: core.join("."), core, prerelease: [] };
}

/**
 * The version that comes after `released` (owner decision 2026-12-29, docs/releasing.md "Version numbers"): raised once, by the highest
 * level that a change since then needs, and never counted from the version `now`. That one stays while it is such a version and
 * high enough, for it never goes back.
 */
export function comingVersion(released: Version, now: Version, level: Level): Version {
  const needed = raised(released, level);
  const isRaisedOnce =
    LEVELS.some((each) => raised(released, each).text === now.text) ||
    // The owner sets it by hand, after HIGHEST_MAJOR_VERSION.
    (released.core[0] === 0 && now.text === "1.0.0");
  return isRaisedOnce && compareVersions(now, needed) >= 0 ? now : needed;
}
