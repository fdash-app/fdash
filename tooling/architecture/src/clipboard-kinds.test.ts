import { readdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { clipboardKindViolations } from "./clipboard-kinds.ts";
import { readSources } from "./read-sources.ts";
import { repoPath } from "./repo-path.ts";

/** Nothing outside the clipboard's folders asks which clipboard there is. */

const repo = fileURLToPath(new URL("../../../", import.meta.url));
const sources = ["packages/web-core/src", "apps/web/src"].flatMap((root) =>
  readdirSync(join(repo, root), { recursive: true, encoding: "utf8" })
    .filter((name) => /\.tsx?$/.test(name))
    .map((name) => repoPath(repo, join(repo, root, name))),
);

describe("the clipboard", () => {
  it("is known only as ClipboardActions outside its folders", async () => {
    expect(sources).toContain("apps/web/src/features/clipboard/use-clipboard.ts");
    expect(
      (await readSources(sources)).flatMap(({ file, source }) => clipboardKindViolations(file, source)),
    ).toEqual([]);
  });

  it("fails the check where an implementation is named elsewhere", () => {
    const source = 'import { draftClipboard } from "x";\nclient.pasteDraft(id);\nclipboard.paste(dir);';
    const file = "apps/web/src/ui/x.tsx";
    expect(clipboardKindViolations(file, source)).toHaveLength(2);
    expect(clipboardKindViolations("apps/web/src/features/clipboard/x.ts", source)).toEqual([]);
    expect(clipboardKindViolations("apps/web/src/ui/x.test.tsx", source)).toEqual([]);
  });
});
