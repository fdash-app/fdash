import { existsSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { allowedNames, idsOf, namedIds, OTHER_MEANINGS } from "./builtin-names.ts";
import { readSources } from "./read-sources.ts";
import { textFiles } from "./text-files.ts";

/** Tests and what only they use may name a plugin, and generated code repeats the contracts. */
const FREE = /\.test\.tsx?$|\/(?:tests|test-support|generated)\//;

const manifests = textFiles("./plugins").filter((file) => /^plugins\/[^/]+\/manifest\.json$/.test(file));
const sources = ["./apps", "./packages", "./rust"]
  .flatMap(textFiles)
  .filter((file) => /\/src\/.*\.(?:tsx?|rs)$/.test(file) && !FREE.test(file));

const idsOfAll = async () => new Set((await readSources(manifests)).flatMap(({ source }) => idsOf(source)));

describe("the names of the built-in plugins", () => {
  it("are those of the plugins and of what they contribute", async () => {
    expect(idsOf(`{ "id": "a-b", "c": [{ "id": "a-b.see" }, { "id": "zip" }] }`)).toEqual(["a-b", "a-b.see"]);
    const ids = await idsOfAll();
    expect(manifests.length).toBeGreaterThan(5);
    expect([...ids]).toEqual(
      expect.arrayContaining(["text-viewer", "text-viewer.text", "image-viewer.image"]),
    );
  });

  it("are found in texts, not in comments and tests", () => {
    const ids = new Set(["a-b", "a-b.see"]);
    const script = `// "a-b"\nconst is = id === "a-b.see" || id === \`a-b\` || id === "a-bc";`;
    expect(namedIds("x.ts", script, ids)).toEqual(["a-b", "a-b.see"]);
    const rust = `/// "a-b.see"\nlet is = c == '"' || id == "a-b";\n#[cfg(test)]\nmod tests {\n    let a = "a-b.see";\n}\n`;
    expect(namedIds("x.rs", rust, ids)).toEqual(["a-b"]);
  });

  it("are found inside a longer text too, as whole words", () => {
    const named = (script: string) => namedIds("x.ts", script, new Set(["a-b", "a-b.see"]));
    expect(named(`id.startsWith("a-b.")`)).toEqual(["a-b"]);
    expect(named(`const at = \`/plugins/a-b/\${page}\`;`)).toEqual(["a-b"]);
    expect(named(`const at = \`\${host}/a-b.see/x\`;`)).toEqual(["a-b", "a-b.see"]);
    expect(named(`fetch("/plugins/a-b/settings")`)).toEqual(["a-b"]);
    expect(named(`"a-bc" + "xa-b" + "x-a-b" + "a-b-c"`)).toEqual([]);
    expect(named(`import { x } from "../a-b/x.ts"; const y = await import("./a-b/y.ts");`)).toEqual([]);
    expect(namedIds("x.rs", `let at = format!("{root}/a-b/x");`, new Set(["a-b"]))).toEqual(["a-b"]);
  });

  it("keep a line of a module's file only as long as the module's folder is there", () => {
    const meanings = {
      "packages/web-core/src/modules/gone/a.ts": { x: "why" },
      "rust/modules/gone/src/a.rs": { y: "why" },
      "apps/web/src/modules/here/a.ts": { z: "why" },
      "apps/web/src/modules/registry.ts": { r: "why" },
      "packages/web-core/src/b.ts": { w: "why" },
    };
    expect(allowedNames(meanings, (folder) => !folder.includes("/gone/"))).toEqual([
      "apps/web/src/modules/here/a.ts: z",
      "apps/web/src/modules/registry.ts: r",
      "packages/web-core/src/b.ts: w",
    ]);
  });

  it("are in no source of the apps, the packages and the core, but where the word means something else", async () => {
    expect(sources).toContain("apps/web/src/tab-kinds/viewer/viewer-view.tsx");
    expect(sources.some((file) => file.startsWith("rust/shared/"))).toBe(true);
    const ids = await idsOfAll();
    const named = (await readSources(sources)).flatMap(({ file, source }) =>
      namedIds(file, source, ids).map((id) => `${file}: ${id}`),
    );
    const allowed = allowedNames(OTHER_MEANINGS, existsSync);
    // Both ways: what no source says any more leaves the list.
    expect(named.sort()).toEqual(allowed.sort());
  });
});
