/**
 * Writes `shared/`: what the native app takes from the web app's sources instead of repeating it. Commands, keys,
 * menus and texts come from `web-core` and the web app's strings, colours and sizes from `theme.css`, icons from the
 * icon set `ui-kit` draws, and `vectors/` says what web-core's rules answer, for the tests of the Rust layer.
 *
 * `node apps/desktop-native/tools/export-shared.mjs` (needs `tsc -b`); `--check` fails when a file is stale.
 */
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { iconFiles } from "./icons.mjs";
import { themeTokens } from "./theme-tokens.mjs";
import { vectors } from "./vectors.mjs";

const SHARED = join(dirname(fileURLToPath(import.meta.url)), "../shared");
const REPOSITORY = join(SHARED, "../../..");
const load = (path) => import(pathToFileURL(join(REPOSITORY, path)).href);

function flattened(texts, prefix = "") {
  return Object.entries(texts).flatMap(([key, value]) =>
    typeof value === "string" ? [[prefix + key, value]] : flattened(value, `${prefix}${key}.`),
  );
}

function commands(core) {
  const all = [...core.CORE_COMMANDS, ...core.filterCommands({})];
  const menuState = {
    selectionMode: false,
    selectionCount: 0,
    hasDraft: false,
    isEnabled: () => true,
    actionBar: { order: { browsing: [], selection: [] }, slots: { browsing: 0, selection: 0 } },
  };
  const ours = new Set(all.map((command) => command.id));
  const menu = (kind) => core.menuCommandIds(kind, menuState).filter((id) => ours.has(id));
  return {
    commands: all.map(({ id, titleKey, icon }) => ({ id, titleKey, icon })),
    keymap: core.DEFAULT_DESKTOP_KEYMAP,
    functionKeys: core
      .functionKeyItems(() => true)
      .map(({ commandId, labelKey }) => ({ commandId, labelKey })),
    menus: { file: menu("file"), tab: menu("tab"), path: menu("path"), app: menu("app"), sort: menu("sort") },
  };
}

const json = (value) => `${JSON.stringify(value, null, 1)}\n`;

async function files() {
  const core = await load("packages/web-core/dist/index.js");
  const { filterCommands } = await load("packages/web-core/dist/modules/filter/index.js");
  const { EN } = await load("apps/web/src/i18n/en.ts");
  const theme = await readFile(join(REPOSITORY, "packages/ui-kit/src/theme.css"), "utf8");
  const icons = await readFile(join(REPOSITORY, "packages/ui-kit/src/icons.tsx"), "utf8");
  return new Map([
    ["commands.json", json(commands({ ...core, filterCommands }))],
    ["texts.json", json(Object.fromEntries(flattened(EN)))],
    ["theme.json", json(themeTokens(theme))],
    ["vectors.json", `${JSON.stringify(await vectors(core, load))}\n`],
    ...(await iconFiles(icons, join(REPOSITORY, "packages/ui-kit"))),
    ["icons/app.svg", await readFile(join(REPOSITORY, "apps/web/public/icons/favicon.svg"), "utf8")],
  ]);
}

const check = process.argv.includes("--check");
const stale = [];
for (const [name, content] of await files()) {
  const path = join(SHARED, name);
  const before = await readFile(path, "utf8").catch(() => null);
  if (before?.replaceAll("\r\n", "\n") === content.replaceAll("\r\n", "\n")) continue;
  stale.push(name);
  if (check) continue;
  await mkdir(dirname(path), { recursive: true });
  await writeFile(path, content);
}
if (check && stale.length > 0) {
  process.stderr.write(`Stale: ${stale.join(", ")}. Run node apps/desktop-native/tools/export-shared.mjs\n`);
  process.exitCode = 1;
}
