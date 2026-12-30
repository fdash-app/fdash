import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import type { VfsPathDto, WindowsPathsDto } from "@fdash-app/contracts";
import { pathStyle } from "@fdash-app/web-core";
import { describe, expect, it } from "vitest";

const repo = fileURLToPath(new URL("../../../", import.meta.url));

/** The core reads and writes the same file (`core-api/src/wire/path_dto.rs`). */
describe("the paths of a core on Windows", () => {
  it("are written by the web app as the core writes and reads them", () => {
    const file = readFileSync(join(repo, "rust/vectors/path-styles.json"), "utf8");
    const vectors = JSON.parse(file) as WindowsPathsDto & {
      readonly windows: readonly (readonly [VfsPathDto, string])[];
    };
    const style = pathStyle(vectors);
    expect(vectors.windows.length).toBeGreaterThan(10);
    expect(vectors.windows.map(([path]) => [path, style.text(path)])).toEqual(vectors.windows);
  });
});
