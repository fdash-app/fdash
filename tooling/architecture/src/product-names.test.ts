import ts from "typescript";
import { describe, expect, it } from "vitest";
import { readSources } from "./read-sources.ts";
import { textFiles } from "./text-files.ts";

/**
 * What fdash says to its users names things by what they do, never by another file manager (owner 2026-12-26).
 * Comments, tests and the project's own records may name one, and stored values keep theirs (`totalCommander`).
 */
const OTHER_PRODUCT = /\b(?:total|double|norton|midnight) commander\b/i;

/** The texts in a source file: strings, templates and what stands between JSX tags, but no comments. */
function texts(file: string, source: string): string[] {
  const found: string[] = [];
  const look = (node: ts.Node): void => {
    if (ts.isStringLiteralLike(node) || ts.isJsxText(node) || ts.isTemplateLiteralToken(node)) {
      found.push(node.text);
    }
    ts.forEachChild(node, look);
  };
  look(ts.createSourceFile(file, source, ts.ScriptTarget.Latest));
  return found;
}

const sources = ["./apps", "./packages", "./plugins", "./templates"]
  .flatMap(textFiles)
  .filter((file) => /(?<!\.test)\.tsx?$/.test(file));
/** Read by users as they are. */
const pages = [
  "README.md",
  "docs/plugins.md",
  ...textFiles("./plugins").filter((file) => /\.json$/.test(file)),
];

describe("the names of other products", { timeout: 60_000 }, () => {
  it("are found in texts, not in comments and stored values", () => {
    const source = `// Total Commander\nconst a = ["totalCommander", "As in Total Commander", <p>Norton Commander</p>];`;
    expect(texts("probe.tsx", source).filter((text) => OTHER_PRODUCT.test(text))).toHaveLength(2);
  });

  it("are in no text a user reads", async () => {
    expect(sources).toContain("apps/web/src/i18n/en.ts");
    const inSources = (await readSources(sources)).flatMap(({ file, source }) =>
      OTHER_PRODUCT.test(source) ? texts(file, source).map((text) => ({ file, text })) : [],
    );
    const inPages = (await readSources(pages)).map(({ file, source }) => ({ file, text: source }));
    const named = [...inSources, ...inPages].filter(({ text }) => OTHER_PRODUCT.test(text));
    expect(named.map(({ file }) => file)).toEqual([]);
  });
});
