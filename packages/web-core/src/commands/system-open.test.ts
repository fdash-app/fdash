import type { EntryDto, VfsPathDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { entryRows, type Row } from "../listing/listing-view.ts";
import { VIEWER_COMMANDS } from "../plugins/viewer-commands.ts";
import { fakeBrowseContext } from "../testing/index.ts";
import { workspaceReducer } from "../workspace/workspace.ts";
import { createWorkspace } from "../workspace/workspace-state.ts";
import { BROWSE_COMMANDS } from "./browse-commands.ts";
import type { BrowseContext } from "./browse-context.ts";
import { CommandRegistry } from "./command-registry.ts";
import { type PlatformInfo, WEB_PLATFORM } from "./platform-info.ts";
import { SYSTEM_COMMANDS } from "./system-open.ts";

const DESKTOP: PlatformInfo = {
  host: "desktop",
  capabilities: { ...WEB_PLATFORM.capabilities, openWithSystem: true, revealInOs: true },
};

const folder: VfsPathDto = { rootId: "media", segments: ["f"] };
const ARCHIVE: VfsPathDto = {
  rootId: "media",
  mount: { source: { rootId: "media", segments: ["a.zip"] }, providerId: "zip.zip" },
  segments: [],
};

function entry(name: string, more: Partial<EntryDto> = {}, parent = folder): EntryDto {
  const path = { ...parent, segments: [...parent.segments, name] };
  return { path, displayName: name, kind: "file", size: 1, mtimeMs: 0, isHidden: false, ...more };
}

const link = (name: string, targetKind?: "file" | "directory") =>
  entry(name, {
    kind: "symlink",
    symlink: targetKind === undefined ? {} : { target: { rootId: "media", segments: ["t"] }, targetKind },
  });

async function run(id: string, item: EntryDto, platform: PlatformInfo = DESKTOP, archive = false) {
  const registry = new CommandRegistry<BrowseContext>();
  for (const command of [...BROWSE_COMMANDS, ...SYSTEM_COMMANDS, ...VIEWER_COMMANDS]) {
    registry.register(command);
  }
  const location = item.path.mount === undefined ? folder : ARCHIVE;
  let workspace = createWorkspace({ panels: ["left", "right"], tabs: ["l1", "r1"] });
  workspace = workspaceReducer(workspace, { type: "navigate", location });
  workspace = workspaceReducer(workspace, { type: "setCursor", name: item.path.segments.at(-1) ?? null });
  const rows: readonly Row[] = entryRows([item]);
  const did: string[] = [];
  const context = fakeBrowseContext({
    workspace,
    platform,
    rowsOf: () => rows,
    mountFile: async () => archive,
    openItem: (row, how) => void did.push(`${how} ${row.displayName}`),
    viewers: {
      count: () => 0,
      kindOf: () => "viewers",
      hasEditors: false,
      switchTo: () => undefined,
      view: ({ name }) => void did.push(`view ${name}`),
      chooseViewer: ({ name }) => void did.push(`choose ${name}`),
    },
    dispatch: (action) => void did.push(action.type),
  });
  const outcome = await registry.execute(id, context);
  return { did, status: outcome.status, offered: registry.isOffered(id, context) };
}

describe("Enter", () => {
  it("gives a file to the system where the app can, else shows it in a viewer or asks", async () => {
    expect((await run("entry.open", entry("a.txt"))).did).toEqual(["open a.txt"]);
    expect((await run("entry.open", entry("a.txt"), WEB_PLATFORM)).did).toEqual(["choose a.txt"]);
  });

  it("keeps an archive and a folder in fdash", async () => {
    expect((await run("entry.open", entry("a.zip"), DESKTOP, true)).did).toEqual([]);
    expect((await run("entry.open", entry("d", { kind: "directory" }))).did).toEqual([
      "focusPanel",
      "navigate",
    ]);
  });

  it("shows a file inside an archive in fdash, which the system has no path to", async () => {
    const inside = entry("a.txt", {}, ARCHIVE);
    expect((await run("entry.open", inside)).did).toEqual(["choose a.txt"]);
  });

  it("takes a link as what it leads to", async () => {
    expect((await run("entry.open", link("l", "file"))).did).toEqual(["open l"]);
    expect((await run("entry.open", link("l", "directory"))).did).toEqual(["focusPanel", "navigate"]);
    expect((await run("entry.open", link("l"))).did).toEqual([]);
  });
});

describe("the system's commands", () => {
  it("are not there in a browser", async () => {
    for (const id of ["entry.openWithSystem", "entry.revealInOs"]) {
      const { did, offered, status } = await run(id, entry("a.txt"), WEB_PLATFORM);
      expect([did, offered, status]).toEqual([[], false, "disabled"]);
    }
  });

  it("open an archive in the system's program and show any item, never one inside an archive", async () => {
    expect((await run("entry.openWithSystem", entry("a.zip"), DESKTOP, true)).did).toEqual(["open a.zip"]);
    expect((await run("entry.revealInOs", entry("d", { kind: "directory" }))).did).toEqual(["reveal d"]);
    expect((await run("entry.revealInOs", link("l"))).did).toEqual(["reveal l"]);
    for (const id of ["entry.openWithSystem", "entry.revealInOs"]) {
      expect((await run(id, entry("a.txt", {}, ARCHIVE))).status).toBe("disabled");
    }
  });

  it('offer "Open with…" for a file no viewer opens, where the system can', async () => {
    expect((await run("entry.openWith", entry("a.bin"))).did).toEqual(["choose a.bin"]);
    expect((await run("entry.openWith", entry("a.bin"), WEB_PLATFORM)).status).toBe("disabled");
  });
});
