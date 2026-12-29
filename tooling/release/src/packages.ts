import type { Versions } from "./release-plan.ts";

/** The image and the desktop app for one platform, as an entry of a matrix in `ci.yml`. */
export interface Package {
  /** What the run's page shows. */
  readonly name: string;
  readonly channel: Channel;
  /** Of its line. */
  readonly version: string;
  readonly runner: string;
  readonly artifact: string;
}
/** The app and image of a release, or those of a beta, which are others beside them (`app-identity.ts`). */
export type Channel = "stable" | "beta";
type Line = "server" | "desktop";

const PLATFORMS: Readonly<Record<Line, Readonly<Record<string, string>>>> = {
  server: { amd64: "ubuntu-latest", arm64: "ubuntu-24.04-arm" },
  // Not `latest`, as in tooling/ci/src/gated-jobs.ts.
  desktop: { Linux: "ubuntu-24.04", Windows: "windows-latest" },
};

/**
 * The packages of a version, by the names under which the run of `dev` keeps them. Those of the coming release say that it is not out:
 * whoever finds them shall not take them for it.
 */
export const packagesOf = (line: Line, version: string, channel: Channel): readonly Package[] =>
  Object.entries(PLATFORMS[line]).map(([platform, runner]) => ({
    name: `${version}, ${platform}`,
    channel,
    version,
    runner,
    artifact: `${channel === "stable" ? "unreleased-" : ""}${line === "server" ? "image" : "desktop"}-${version}-${platform}`,
  }));

/**
 * What the run of a commit of `dev` packages (docs/releasing.md "What a push does"): of every version that is not released yet
 * the packages that a push of the commit to `main` publishes, and those of the lines that get a beta.
 */
export function packagesOfRun(
  unreleased: Partial<Versions>,
  betas: Partial<Versions>,
): Readonly<Record<Line, readonly Package[]>> {
  const of = (line: Line) => [
    ...(unreleased[line] === undefined ? [] : packagesOf(line, unreleased[line], "stable")),
    ...(betas[line] === undefined ? [] : packagesOf(line, betas[line], "beta")),
  ];
  return { server: of("server"), desktop: of("desktop") };
}
