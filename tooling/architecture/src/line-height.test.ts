import { readdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { lowLineViolations } from "./line-height.ts";
import { readSources } from "./read-sources.ts";
import { repoPath } from "./repo-path.ts";

const repo = fileURLToPath(new URL("../../../", import.meta.url));
const sources = (dir: string) =>
  readdirSync(join(repo, dir), { recursive: true, encoding: "utf8" })
    .filter((name) => /\.tsx?$/.test(name) && !/\.test\.tsx?$/.test(name))
    .map((name) => repoPath(repo, join(repo, dir, name)));

describe("lines as high as their letters", () => {
  it("are in all of the UI, so that a label which is cut at its end keeps the bottom of its letters", async () => {
    const files = ["packages/ui-kit/src", "apps/web/src"].flatMap(sources);
    expect((await readSources(files)).flatMap(({ file, source }) => lowLineViolations(file, source))).toEqual(
      [],
    );
  });

  it("fails on lower ones that are not listed with a reason", () => {
    const source = [
      `const a = "truncate leading-tight";`,
      `const b = "fine:leading-none leading-snug leading-normal";`,
      `const c = "leading-(--fd-tool-text-height)";`,
      `const d = "fine:text-sm/4 text-meta/tight text-muted-fg/60 text-sm";`,
    ].join("\n");
    expect(lowLineViolations("x.tsx", source)).toEqual([
      "x.tsx:1: leading-tight (use leading-snug)",
      "x.tsx:2: leading-none (use leading-snug)",
      "x.tsx:4: text-sm/4 (use leading-snug)",
      "x.tsx:4: text-meta/tight (use leading-snug)",
    ]);
    expect(lowLineViolations("x.tsx", source, { "x.tsx": "test" })).toEqual([]);
  });
});
