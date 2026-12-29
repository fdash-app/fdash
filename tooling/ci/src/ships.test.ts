import { existsSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { DEVELOPMENT, shipsAnotherContent } from "./ships.ts";

const PATHS = [
  ...["package.json", "Dockerfile", "docs/testing.md", "README.md", "apps/web/src/main.tsx"],
  ...["rust/crates/domain/src/lib.rs", "rust/crates/core-api/tests/api/dispatcher.rs"],
  ...["apps/desktop/src/main/main.ts", "apps/web/src/app.test.tsx", ".github/workflows/ci.yml"],
];
const TREE = PATHS.map((path) => ({ path, content: "1" }));
const changed = (path: string) =>
  [...TREE.filter((file) => file.path !== path), { path, content: "2" }].toSorted(
    (a, b) => PATHS.indexOf(a.path) - PATHS.indexOf(b.path),
  );

describe("whether a commit ships something else", () => {
  it.each([
    "package.json",
    "Dockerfile",
    "apps/web/src/main.tsx",
    "rust/crates/domain/src/lib.rs",
    "apps/desktop/src/main/main.ts",
    "a-new-folder/file.ts",
  ])("it does after a change of %s", (path) => {
    expect(shipsAnotherContent(TREE, changed(path))).toBe(true);
  });

  it.each([
    "docs/testing.md",
    "README.md",
    "apps/web/src/app.test.tsx",
    "rust/crates/core-api/tests/api/dispatcher.rs",
    ".github/workflows/ci.yml",
    "e2e/smoke.spec.ts",
    "tooling/conformance/src/cli.ts",
    "tooling/architecture/src/rules.ts",
    "biome.json",
  ])("it does not after a change of %s", (path) => {
    expect(shipsAnotherContent(TREE, changed(path))).toBe(false);
  });

  it("of the server it does not after a change of the desktop app", () => {
    expect(shipsAnotherContent(TREE, changed("apps/desktop/src/main/main.ts"), ["desktop"])).toBe(false);
    expect(shipsAnotherContent(TREE, changed("rust/crates/domain/src/lib.rs"), ["desktop"])).toBe(true);
  });

  it("knows only places that exist as those of the development", () => {
    const root = join(import.meta.dirname, "../../..");
    expect(DEVELOPMENT.filter((place) => !existsSync(join(root, place)))).toEqual([]);
  });

  it("it does when a file is gone", () => {
    expect(shipsAnotherContent(TREE, TREE.slice(1))).toBe(true);
  });
});
