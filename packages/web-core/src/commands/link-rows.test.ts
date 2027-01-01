import type { EntryDto, LinkTargetKindDto, VfsPathDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { rowEntryIcon } from "../listing/file-type.ts";
import {
  actsAs,
  entryRows,
  extensionOf,
  nameCollator,
  type Row,
  viewEntries,
  withParentRow,
} from "../listing/listing-view.ts";
import { partRows } from "../listing/part-rows.ts";
import { fakeBrowseContext } from "../testing/index.ts";
import { workspaceReducer } from "../workspace/workspace.ts";
import { activeFolder, createWorkspace, type WorkspaceAction } from "../workspace/workspace-state.ts";
import { BROWSE_COMMANDS } from "./browse-commands.ts";
import type { BrowseContext } from "./browse-context.ts";
import { CommandRegistry } from "./command-registry.ts";

const media: VfsPathDto = { rootId: "media", segments: [] };
const at = (name: string): VfsPathDto => ({ rootId: "media", segments: [name] });

function entry(name: string, kind: EntryDto["kind"], to?: LinkTargetKindDto, target = "there"): EntryDto {
  const link = to === undefined ? {} : { target: at(target), targetKind: to };
  return {
    path: at(name),
    displayName: name,
    kind,
    mtimeMs: 0,
    isHidden: false,
    ...(kind === "symlink" ? { symlink: link } : {}),
  };
}

const ENTRIES = [
  entry("a.txt", "file"),
  entry("b.dir", "symlink", "directory"),
  entry("c.zip", "symlink", "file", "real.zip"),
  entry("d", "symlink"),
  entry("e", "directory"),
  { ...entry("f.lnk", "file"), shortcut: at("e") },
];

const view = (): readonly Row[] =>
  viewEntries(entryRows(ENTRIES), {
    sort: { key: "name", dir: "asc" },
    showHidden: false,
    collator: nameCollator("en"),
  });

/** Enter on the row `name`: where it went, what was mounted, viewed, and whether the dead link was told. */
async function open(name: string) {
  const registry = new CommandRegistry<BrowseContext>();
  for (const command of BROWSE_COMMANDS) registry.register(command);
  let workspace = createWorkspace({ panels: ["left", "right"], tabs: ["l1", "r1"] });
  const done = { mounted: [] as VfsPathDto[], viewed: [] as string[], dead: 0 };
  const dispatch = (action: WorkspaceAction) => {
    workspace = workspaceReducer(workspace, action);
  };
  dispatch({ type: "navigate", location: media });
  dispatch({ type: "setCursor", name });
  const context = () =>
    fakeBrowseContext({
      workspace,
      dispatch,
      rowsOf: () => withParentRow(view(), media),
      mountFile: async (path) => {
        done.mounted.push(path);
        return false;
      },
      viewers: {
        count: () => 1,
        kindOf: () => "viewers",
        hasEditors: false,
        switchTo: () => undefined,
        view: ({ name: viewed }) => void done.viewed.push(viewed),
        chooseViewer: () => undefined,
      },
      noteDeadLink: () => {
        done.dead += 1;
      },
    });
  await registry.execute("entry.open", context());
  return { ...done, location: activeFolder(workspace)?.location };
}

describe("a link behaves as what it leads to", () => {
  it("stands among the folders when it leads to one, and has its extension only as a file", () => {
    expect(view().map((row) => row.displayName)).toEqual(["b.dir", "e", "a.txt", "c.zip", "d", "f.lnk"]);
    expect(view().map(extensionOf)).toEqual(["", "", "txt", "zip", "", "lnk"]);
    expect(view().map(actsAs)).toEqual(["directory", "directory", "file", "file", "symlink", "file"]);
  });

  it("is a row of a listing in parts as of one in one piece", () => {
    const rows = partRows(media, {
      type: "part",
      names: ["b.dir", "d"],
      kinds: "ss",
      sizes: [null, null],
      times: [0, 0],
      targets: [{ at: 0, path: at("there"), kind: "directory" }],
    });
    expect(rows?.map(actsAs)).toEqual(["directory", "symlink"]);
  });

  it("is entered by its own path when it leads to a folder", async () => {
    await expect(open("b.dir")).resolves.toMatchObject({ location: at("b.dir"), viewed: [], dead: 0 });
  });

  it("opens as a file when it leads to one, an archive by the path of the archive itself", async () => {
    await expect(open("c.zip")).resolves.toMatchObject({
      mounted: [at("real.zip")],
      viewed: ["c.zip"],
      location: media,
    });
  });

  it("goes to the folder of a shortcut, which has the folder icon and stays a file", async () => {
    await expect(open("f.lnk")).resolves.toMatchObject({ location: at("e"), mounted: [], viewed: [] });
    const row = view().at(-1);
    expect(row).toMatchObject({ kind: "file", shortcut: at("e") });
    expect(row && rowEntryIcon(row)).toBe("folder");
  });

  it("knows a shortcut of a listing in parts", () => {
    const rows = partRows(media, {
      type: "part",
      names: ["f.lnk"],
      kinds: "f",
      sizes: [1],
      times: [0],
      shortcuts: [{ at: 0, path: at("e") }],
    });
    expect(rows?.map((row) => row.shortcut)).toEqual([at("e")]);
  });

  it("says that it leads nowhere and stays where it is", async () => {
    await expect(open("d")).resolves.toMatchObject({ location: media, mounted: [], viewed: [], dead: 1 });
  });
});
