import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

/** A plugin that changes files without the preview while the owner allows it (ADR-0061, 4). */
export const NOTES_PLUGIN = { name: "E2E notes", command: "Write a note", plan: "Write note.txt" } as const;

const MANIFEST = {
  id: "e2e-notes",
  name: NOTES_PLUGIN.name,
  version: "1.0.0",
  api: "^0.7.2",
  entry: { server: "server.js" },
  permissions: { fs: "none", network: [], changes: "direct" },
  activation: ["onCommand:e2e-notes.write"],
  contributes: {
    commands: [
      {
        id: "e2e-notes.write",
        title: NOTES_PLUGIN.command,
        placements: ["contextMenu"],
        when: "targetExtensions in ['.draft']",
      },
    ],
  },
};

const SERVER = `const text = (val) => ({ tag: "text", val });
export default {
  create() {
    return {
      lifecycle: {
        hello: () => ({ apiVersion: "0.7.2", requires: ["commands"], uses: [] }),
        activate() {},
        deactivate() {},
      },
      commands: {
        invoke(_call, { cwd }) {
          const path = { ...cwd, segments: [...cwd.segments, text("note.txt")] };
          const operations = [{ tag: "writeFile", val: { path, content: text("a note") } }];
          const plan = { title: "${NOTES_PLUGIN.plan}", operations, conflictPolicy: "rename" };
          return { tag: "submitPlan", val: { ...plan, direct: true } };
        },
      },
    };
  },
};
`;

/** Installs the plugin of `desktop-direct-changes.spec.ts` (`<config>/plugins/e2e-notes/1.0.0`). */
export function writeNotesPlugin(config: string): void {
  const folder = join(config, "plugins", "e2e-notes", "1.0.0");
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, "manifest.json"), JSON.stringify(MANIFEST));
  writeFileSync(join(folder, "server.js"), SERVER);
}
