import type { Area } from "./areas.ts";
import { contentHash, type TreeFile } from "./content-hash.ts";

/** Tests, and what only they read. */
const TEST = /\.test\.[cm]?tsx?$|\/test-support\/|^rust\/(?:crates|modules)\/[^/]+\/(?:tests|benches)\//;

/** What only develops fdash. Folders end with "/". Never add one without having looked at what the Dockerfile and the staging read. */
export const DEVELOPMENT = [
  ...["packages/contracts/api/", "templates/", "rust/vectors/"],
  ...["architecture", "api-guard", "bench", "check", "dev", "sample-screens", "wasm-test-plugin"].map(
    (name) => `tooling/${name}/`,
  ),
  ...["biome.json", "dependency-cruiser.config.mjs", "eslint.config.mjs", "knip.json"],
  ...[
    "vitest.config.ts",
    "vitest.conformance.config.ts",
    "vitest.perf.config.ts",
    "vitest.rust-plugins.config.ts",
  ],
];

/**
 * Whether two commits differ in anything that the image or the desktop app holds or is made with. A file that nobody thought of
 * counts: a version too many costs little, and a missing one would hide a change. `ignores`: what the package in question has not.
 */
export function shipsAnotherContent(
  then: readonly TreeFile[],
  now: readonly TreeFile[],
  ignores: readonly Area[] = [],
): boolean {
  const ships = ({ path }: TreeFile) =>
    !TEST.test(path) &&
    !DEVELOPMENT.some((place) => (place.endsWith("/") ? path.startsWith(place) : path === place));
  const hash = (tree: readonly TreeFile[]) =>
    contentHash(tree.filter(ships), ["docs", "browserTests", "conformance", "ci", ...ignores]);
  return hash(then) !== hash(now);
}
