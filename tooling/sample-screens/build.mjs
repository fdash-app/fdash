// Builds the plugin of the described screens into a folder: `node tooling/sample-screens/build.mjs <folder>`,
// or its code alone into a file, as `pnpm release:raise` keeps it: `... build.mjs --code <file>`.
import { copyFile, mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { rolldown } from "rolldown";
import { SHORTCUTS } from "../../packages/plugin-sdk/src/screen/samples/shortcuts-in-manifest.ts";
import { componentFile } from "../rust-plugins/plugins.mjs";

const SCREENS = {
  library: "Library",
  greeting: "Greeting",
  importer: "Importer",
  duplicates: "Duplicates",
  rename: "Rename",
  "hard-cases": "Hard cases",
  health: "Health",
  "loose-parts": "Loose parts",
  covers: "Covers",
  notes: "Notes",
  albums: "Albums",
  backup: "Backup",
  pictures: "Pictures",
  shelf: "Shelf",
  "full-bar": "Full bar",
  lookup: "Lookup",
  bare: "Bare",
  shortcuts: "Shortcuts",
  reader: "Reader",
  log: "Log",
  workbench: "Workbench",
};

const FACTS_KEYS = [
  { id: "previous", title: "Previous file", keys: ["PageUp"] },
  { id: "next", title: "Next file", keys: ["PageDown"] },
];

/** The viewers of the files with this ending and their screen, which opens with a file and has no command. */
function factsOf(plugin, ending) {
  const extensions = [`.${ending}`];
  const screen = `${plugin}.facts`;
  return {
    screen: { id: screen, title: "Facts", shortcuts: FACTS_KEYS },
    // Without a type of its own such a file is a text by its content, which another viewer opens.
    fileTypes: [{ id: ending, title: "Facts", icon: "assets/facts.svg", extensions }],
    // The second one says nothing of what it reads, and works the same.
    viewers: [
      { id: `${plugin}.facts-viewer`, title: "Facts", screen, reads: "text", extensions },
      { id: `${plugin}.plain-facts-viewer`, title: "Plain facts", screen, extensions },
    ],
  };
}

const { screen: FACTS, ...OF_FACTS } = factsOf("sample-screens", "facts");

const LINES = { id: "sample-screens.lines", title: "Lines" };
const LINES_VIEWER = {
  ...{ id: "sample-screens.lines-viewer", title: "Lines", screen: LINES.id },
  ...{ reads: "text", extensions: [".lines"] },
};

/** `when`: where the menu offers its commands; without it everywhere. */
const manifestOf = (when) => ({
  id: "sample-screens",
  name: "Sample screens",
  version: "1.0.0",
  api: "^0.7.2",
  entry: { server: "server.js" },
  capabilities: { requires: ["tasks", "commands", "screens"], uses: [] },
  permissions: { fs: "read", network: [] },
  contributes: {
    commands: Object.entries(SCREENS).map(([id, title]) => ({
      id: `sample-screens.open-${id}`,
      title: `Open ${title}`,
      placements: ["contextMenu"],
      ...(when === undefined ? {} : { when }),
      page: `sample-screens.${id}`,
    })),
    screens: [
      ...Object.entries(SCREENS).map(([id, title]) => ({
        id: `sample-screens.${id}`,
        title,
        ...(id === "shortcuts" ? { shortcuts: SHORTCUTS } : {}),
      })),
      FACTS,
      LINES,
    ],
    ...OF_FACTS,
    fileTypes: [
      ...OF_FACTS.fileTypes,
      { id: "lines", title: "Lines", icon: "assets/facts.svg", extensions: LINES_VIEWER.extensions },
    ],
    viewers: [...OF_FACTS.viewers, LINES_VIEWER],
    settings: {
      type: "object",
      properties: {
        size: {
          ...{ type: "string", title: "Size of covers", default: "small" },
          ...{ enum: ["small", "large"], enumTitles: ["Small", "Large"] },
        },
      },
    },
  },
});

const FACTS_ICON = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect x="5" y="3" width="14" height="18"/></svg>\n`;
const logo = (colour) =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 60"><text x="4" y="42" font-family="sans-serif" font-size="40" font-weight="700" fill="${colour}">Sample</text></svg>\n`;

async function writeCode(file, minify = false, entry = "src/plugin.mjs") {
  const bundle = await rolldown({
    input: fileURLToPath(new URL(entry, import.meta.url)),
    platform: "neutral",
    resolve: { conditionNames: ["@fdash-app/source", "import", "default"] },
  });
  await bundle.write({ file, format: "esm", minify });
}

export async function buildScreensPlugin(folder, when) {
  await mkdir(join(folder, "assets"), { recursive: true });
  await writeCode(join(folder, "server.js"));
  await writeFile(join(folder, "manifest.json"), JSON.stringify(manifestOf(when), null, 2));
  await writeFile(join(folder, "assets", "facts.svg"), FACTS_ICON);
  await writeFile(join(folder, "assets", "logo.svg"), logo("#1a1a1a"));
  await writeFile(join(folder, "assets", "logo-dark.svg"), logo("#f2f2f2"));
}

const EDITOR_KEYS = [
  { id: "save", title: "Save", keys: ["Ctrl+S"] },
  { id: "saveNow", title: "Save without the preview", keys: ["Ctrl+Shift+S"] },
];

/** An editor of `.lines` files, a plugin of its own: with it fdash offers "Edit" for them. */
export async function buildEditorPlugin(folder) {
  const screen = "sample-editor.draft";
  const manifest = {
    ...{ id: "sample-editor", name: "Sample editor", version: "1.0.0", api: "^0.7.2" },
    entry: { server: "server.js" },
    capabilities: { requires: ["screens"], uses: [] },
    permissions: { fs: "read", network: [], changes: "direct" },
    contributes: {
      screens: [{ id: screen, title: "Draft", shortcuts: EDITOR_KEYS }],
      editors: [
        {
          ...{ id: "sample-editor.lines", title: "Line editor", screen },
          ...{ reads: "text", extensions: LINES_VIEWER.extensions },
        },
      ],
    },
  };
  await mkdir(folder, { recursive: true });
  await writeCode(join(folder, "server.js"), false, "src/editor-plugin.mjs");
  await writeFile(join(folder, "manifest.json"), JSON.stringify(manifest, null, 2));
}

/** The viewers "Facts" of the samples in Rust, which `build-plugins.mjs sample-screens` built, as a plugin for `.rsfacts` files. */
export async function buildRustViewerPlugin(folder) {
  const id = "sample-screens-rust";
  const { screen, ...contributed } = factsOf(id, "rsfacts");
  const manifest = {
    ...{ id, name: "Sample screens in Rust", version: "1.0.0", api: "^0.7.2" },
    entry: { server: "server.wasm", runtime: "wasm" },
    capabilities: { requires: ["screens"], uses: [] },
    permissions: { fs: "read", network: [] },
    contributes: { screens: [screen], ...contributed },
  };
  await mkdir(join(folder, "assets"), { recursive: true });
  await copyFile(componentFile("sample-screens"), join(folder, "server.wasm"));
  await writeFile(join(folder, "manifest.json"), JSON.stringify(manifest, null, 2));
  await writeFile(join(folder, "assets", "facts.svg"), FACTS_ICON);
}

const [target, file] = process.argv.slice(2);
if (import.meta.main) await (target === "--code" ? writeCode(file, true) : buildScreensPlugin(target));
