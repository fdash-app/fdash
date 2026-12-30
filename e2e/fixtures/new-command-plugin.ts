import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const MANIFEST = {
  id: "e2e-new",
  name: "E2E new",
  version: "1.0.0",
  api: "^0.7.2",
  entry: { server: "server.js" },
  permissions: { fs: "read", network: [] },
  contributes: {
    commands: [
      {
        id: "e2e-new.note",
        title: "New note",
        shortTitle: "Note",
        placements: ["contextMenu"],
        category: "new",
        // Only in a view no other spec asks for, so that the submenu "New" has its two items elsewhere.
        when: "showHidden && sortDescending",
      },
    ],
  },
};

const SERVER = `export default {
  create() {
    return {
      lifecycle: {
        hello: () => ({ apiVersion: "0.7.2", requires: ["commands"], uses: [] }),
        activate() {},
        deactivate() {},
      },
      commands: { invoke: () => ({ tag: "showMessage", val: { level: "info", text: "A note was asked for" } }) },
    };
  },
};
`;

/** Installs the plugin of the specs `*-command-categories.spec.ts` with a command in "New". */
export function writeNewCommandPlugin(config: string): void {
  const folder = join(config, "plugins", "e2e-new", "1.0.0");
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, "manifest.json"), JSON.stringify(MANIFEST));
  writeFileSync(join(folder, "server.js"), SERVER);
}
