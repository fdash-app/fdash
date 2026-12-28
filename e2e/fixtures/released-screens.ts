import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

/** Where `pnpm api:update --release` keeps the sample screens as each released SDK built them (ADR-0048). */
const KEPT = resolve(import.meta.dirname, "../../packages/contracts/api/plugin");

interface ReleasedScreens {
  /** Of the plugin API, such as `0.6.2`. */
  readonly version: string;
  /** The file in `work/screens` whose menu offers them, and them alone. */
  readonly file: string;
  readonly id: string;
  readonly code: string;
}

/** Every version that is kept. The plugins have ids of their own, as they run beside the current samples. */
export const RELEASED_SCREENS: readonly ReleasedScreens[] = readdirSync(KEPT, { recursive: true })
  .map(String)
  .filter((file) => file.endsWith(".js"))
  .map((file) => {
    const version = /([^\\/]+)\.js$/.exec(file)?.[1] ?? "";
    const id = `screens-${version.replaceAll(".", "-")}`;
    return { version, id, file: `sample.${id}`, code: join(KEPT, file) };
  });

/** The samples of both first releases that the specs use. */
const SCREENS = { library: "Library", greeting: "Greeting", importer: "Importer" };

/** Installs them as plugins (`<config>/plugins/screens-0-6-2/1.0.0`). */
export function writeReleasedScreens(config: string): void {
  for (const { id, version, code } of RELEASED_SCREENS) {
    const folder = join(config, "plugins", id, "1.0.0");
    mkdirSync(folder, { recursive: true });
    const manifest = {
      ...{ id, name: `Screens of ${version}`, version: "1.0.0", api: `^${version}` },
      entry: { server: "server.js" },
      capabilities: { requires: ["tasks", "commands", "screens"], uses: [] },
      permissions: { fs: "read", network: [] },
      contributes: {
        commands: Object.entries(SCREENS).map(([name, title]) => ({
          ...{ id: `${id}.open-${name}`, title: `Open ${title}`, page: `${id}.${name}` },
          ...{ placements: ["contextMenu"], when: `targetExtensions in ['.${id}']` },
        })),
        screens: Object.entries(SCREENS).map(([name, title]) => ({ id: `${id}.${name}`, title })),
      },
    };
    writeFileSync(join(folder, "manifest.json"), JSON.stringify(manifest));
    writeFileSync(join(folder, "server.js"), readFileSync(code, "utf8").replaceAll("sample-screens", id));
  }
}
