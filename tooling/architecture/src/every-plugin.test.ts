import { matchesGlob } from "node:path";
import {
  manifestProblems,
  type PluginManifest,
  parsePluginManifest,
  pluginRuntime,
  WITHDRAWN_PLUGIN_CAPABILITIES,
} from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { letterKeys } from "./letter-keys.ts";
import { readSources } from "./read-sources.ts";
import { textFiles } from "./text-files.ts";

/**
 * No built-in plugin, nor the template or a plugin of the conformance suite, uses an old way (plan step 14,
 * docs/progress/viewers-as-plugins-plan.md "The last step"). The plugins that other tests put together have no manifest file:
 * those of `e2e/fixtures`, the sample screens and the Wasm test plugin run in the core, which refuses another version. That the elements of the sample screens are in today's schema
 * is tested beside them (`tooling/sample-screens/src/samples.test.ts`).
 */
const PLUGINS = ["plugins/*", "templates/plugin", "tooling/conformance/plugins/*"];
const inPlugins = (file: string, rest: string) => PLUGINS.some((dir) => matchesGlob(file, `${dir}/${rest}`));

const files = textFiles(".");
const manifests = files.filter((file) => inPlugins(file, "manifest.json"));
const sources = files.filter(
  (file) => inPlugins(file, "**/*.{ts,js,mjs}") && !file.endsWith(".test.ts") && !file.endsWith(".d.ts"),
);

/** Viewers that are a page and not a described screen, each with its reason. */
const PAGE_VIEWERS: Readonly<Record<string, string>> = {
  "plugins/pdf-viewer/manifest.json": "pdf.js draws it, which needs a page",
  "plugins/image-viewer/manifest.json": "until step 13 makes it a described screen",
  "templates/plugin/manifest.json": "the example of a page",
  "tooling/conformance/plugins/pages/manifest.json": "tests how pages are served",
};

const API = `^${pluginRuntime.PLUGIN_API_VERSION}`;

/** What is wrong with a manifest for today's fdash (empty: nothing). */
function oldWays(raw: unknown): string[] {
  const parsed = parsePluginManifest(raw);
  if (!parsed.success) return parsed.error.issues.map(({ path, message }) => `${path.join(".")}: ${message}`);
  const { api, capabilities } = parsed.data;
  return [
    ...manifestProblems(parsed.data),
    ...(api === API ? [] : [`api is ${api}, not ${API}`]),
    ...[...capabilities.requires, ...capabilities.uses]
      .filter((name) => name in WITHDRAWN_PLUGIN_CAPABILITIES)
      .map((name) => `the capability ${name} is withdrawn`),
  ];
}

const hasPageViewer = (raw: unknown) =>
  ((raw as Partial<PluginManifest>).contributes?.viewers ?? []).some((viewer) => "page" in viewer);

describe("the built-in plugins, the template and the plugins of the conformance suite", () => {
  it("has a manifest for today's plugin API", async () => {
    expect(manifests).toEqual(
      expect.arrayContaining([
        "plugins/text-viewer/manifest.json",
        "templates/plugin/manifest.json",
        "tooling/conformance/plugins/screens/manifest.json",
      ]),
    );
    const wrong = (await readSources(manifests)).flatMap(({ file, source }) =>
      oldWays(JSON.parse(source)).map((problem) => `${file}: ${problem}`),
    );
    expect(wrong).toEqual([]);
  });

  it("shows files with a described screen, but for the pages with a reason", async () => {
    const pages = (await readSources(manifests)).filter(({ source }) => hasPageViewer(JSON.parse(source)));
    expect(pages.map(({ file }) => file).sort()).toEqual(Object.keys(PAGE_VIEWERS).sort());
  });

  it("names its letters as shortcuts, and asks no pressed key for one", async () => {
    expect(sources).toEqual(
      expect.arrayContaining([
        "plugins/pdf-viewer/src/main.ts",
        "tooling/conformance/plugins/pages/ui/app.js",
      ]),
    );
    const wrong = (await readSources(sources)).flatMap(({ file, source }) =>
      letterKeys(file, source).map((line) => `${file}:${line}`),
    );
    expect(wrong).toEqual([]);
  });

  it("fails on an old version, a withdrawn capability and an unknown one", async () => {
    const [first] = await readSources(["templates/plugin/manifest.json"]);
    const manifest = JSON.parse(first?.source ?? "") as PluginManifest;
    expect(oldWays({ ...manifest, api: "^0.6.0" })).toEqual([`api is ^0.6.0, not ${API}`]);
    expect(oldWays({ ...manifest, capabilities: { requires: ["frame.v1"], uses: [] } })).toContain(
      "the capability frame.v1 is withdrawn",
    );
    expect(oldWays({ ...manifest, version: 1 })).not.toEqual([]);
  });

  it.each([
    'if (event.key === "f") find();',
    'if ("F" !== event.key) return;',
    'if (event.code === "KeyF") find();',
    'if (event.key.toLowerCase() === "f") find();',
    'const { key } = event; if (key === "f") find();',
    'switch (event.key) { case "f": find(); }',
    'if (["f", "g"].includes(event.key)) find();',
    'if (new Set(["f"]).has(event.key)) find();',
    "({ f: find })[event.key]?.();",
    "const KEYS = { KeyF: find };",
    "const KEYS = { f: find }; KEYS[event.key]?.();",
    'const KEYS = new Map([["f", find]]); KEYS.get(event.key)?.();',
    "if (event.keyCode === 70) find();",
    "switch (event.keyCode) { case 70: find(); }",
  ])("finds the letter in %s", (source) => {
    expect(letterKeys("page.ts", source)).toHaveLength(1);
  });

  it.each([
    'if (event.key === "Enter" && !event.shiftKey) next();',
    'if (event.key === " " || event.code === "Space") next();',
    'if (event.key === "ArrowLeft") back();',
    'switch (event.key) { case "Escape": close(); }',
    'if (["Home", "End"].includes(event.key)) go(event.key);',
    'page.onShortcut("f", find);',
    'if (unit === "f") return;',
    "const KEYS = { Home: first, End: last }; KEYS[event.key]?.();",
    "if (event.keyCode === 13) next();",
  ])("lets pass %s", (source) => {
    expect(letterKeys("page.ts", source)).toEqual([]);
  });
});
