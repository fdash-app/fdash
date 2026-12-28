// Builds the plugin of the described screens into a folder: `node tooling/sample-screens/build.mjs <folder>`,
// or its code alone into a file, as `pnpm api:update --release` keeps it: `... build.mjs --code <file>`.
import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { rolldown } from "rolldown";
import { SHORTCUTS } from "../../packages/plugin-sdk/src/screen/samples/shortcuts-in-manifest.ts";

const SCREENS = {
  library: "Library",
  greeting: "Greeting",
  importer: "Importer",
  duplicates: "Duplicates",
  rename: "Rename",
  "hard-cases": "Hard cases",
  covers: "Covers",
  notes: "Notes",
  albums: "Albums",
  backup: "Backup",
  pictures: "Pictures",
  shelf: "Shelf",
  "full-bar": "Full bar",
  shortcuts: "Shortcuts",
};

/** The screen of the viewers, which opens with a file and has no command. */
const FACTS = "sample-screens.facts";
const FACTS_KEYS = [
  { id: "previous", title: "Previous file", keys: ["PageUp"] },
  { id: "next", title: "Next file", keys: ["PageDown"] },
];

/** `when`: where the menu offers its commands; without it everywhere. */
const manifestOf = (when) => ({
  id: "sample-screens",
  name: "Sample screens",
  version: "1.0.0",
  api: "^0.6.3",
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
      { id: FACTS, title: "Facts", shortcuts: FACTS_KEYS },
    ],
    // Without a type of its own such a file is a text by its content, which another viewer opens.
    fileTypes: [{ id: "facts", title: "Facts", icon: "assets/facts.svg", extensions: [".facts"] }],
    // The second one says nothing of what it reads, and works the same.
    viewers: [
      {
        id: "sample-screens.facts-viewer",
        title: "Facts",
        screen: FACTS,
        reads: "text",
        extensions: [".facts"],
      },
      {
        id: "sample-screens.plain-facts-viewer",
        title: "Plain facts",
        screen: FACTS,
        extensions: [".facts"],
      },
    ],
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

async function writeCode(file, minify = false) {
  const bundle = await rolldown({
    input: fileURLToPath(new URL("src/plugin.mjs", import.meta.url)),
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

const [target, file] = process.argv.slice(2);
if (import.meta.main) await (target === "--code" ? writeCode(file, true) : buildScreensPlugin(target));
