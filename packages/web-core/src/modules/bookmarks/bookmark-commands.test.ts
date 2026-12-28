import type { BookmarkDto, VfsPathDto } from "@fdash-app/contracts";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import type { BrowseContext } from "../../commands/browse-context.ts";
import { CommandRegistry } from "../../commands/command-registry.ts";
import {
  addKindWithoutListing,
  fakeBrowseContext,
  folderIn,
  tabWithoutListing,
} from "../../testing/index.ts";
import { workspaceReducer } from "../../workspace/workspace.ts";
import {
  createWorkspace,
  folderOf,
  type WorkspaceAction,
  type WorkspaceState,
} from "../../workspace/workspace-state.ts";
import { BOOKMARK_ROW_ITEMS, bookmarkCommands } from "./bookmark-commands.ts";
import { bookmarkId } from "./bookmark-list.ts";

const movies: VfsPathDto = { rootId: "media", segments: ["Movies"] };
const music: VfsPathDto = { rootId: "media", segments: ["Music"] };
/** The last segment of a test path (all are text). */
const name = (path: VfsPathDto): string => {
  const last = path.segments.at(-1);
  return typeof last === "string" ? last : "";
};

function setup(options: { bookmarks?: readonly BookmarkDto[]; location?: VfsPathDto | null } = {}) {
  const calls: string[] = [];
  const list = options.bookmarks ?? [];
  const registry = new CommandRegistry<BrowseContext>();
  for (const command of bookmarkCommands({
    bookmarks: () => list,
    add: (path) => void calls.push(`add ${name(path)}`),
    remove: (path) => void calls.push(`remove ${name(path)}`),
    openHotlist: () => void calls.push("hotlist"),
  })) {
    registry.register(command);
  }
  let workspace: WorkspaceState = createWorkspace({ panels: ["left", "right"], tabs: ["l1", "r1"] });
  const location = options.location === undefined ? movies : options.location;
  if (location !== null) workspace = workspaceReducer(workspace, { type: "navigate", location });
  let next = 0;
  const context = (target?: VfsPathDto): BrowseContext =>
    fakeBrowseContext({
      workspace,
      dispatch: (action: WorkspaceAction) => {
        workspace = workspaceReducer(workspace, action);
      },
      newTabId: () => `n${++next}`,
      ...(target === undefined ? {} : { targetItem: bookmarkId(target) }),
    });
  return { registry, context, calls, workspace: () => workspace };
}

let removeKind: (() => void) | undefined;
beforeAll(() => {
  removeKind = addKindWithoutListing();
});
afterAll(() => removeKind?.());

describe("the bookmarks module's commands", () => {
  it("bookmark the tab's folder, then offer only to remove it", async () => {
    const fresh = setup();
    expect(fresh.registry.isEnabled("bookmark.add", fresh.context())).toBe(true);
    expect(fresh.registry.isEnabled("bookmark.remove", fresh.context())).toBe(false);
    await fresh.registry.execute("bookmark.add", fresh.context());
    expect(fresh.calls).toEqual(["add Movies"]);

    const marked = setup({ bookmarks: [{ path: movies }] });
    expect(marked.registry.isEnabled("bookmark.add", marked.context())).toBe(false);
    await marked.registry.execute("bookmark.remove", marked.context());
    expect(marked.calls).toEqual(["remove Movies"]);
  });

  it("act on the folder a file's tab belongs to, as the hotlist offers it there too", async () => {
    for (const [bookmarks, runs, other, call] of [
      [[], "bookmark.add", "bookmark.remove", "add Movies"],
      [[{ path: movies }], "bookmark.remove", "bookmark.add", "remove Movies"],
    ] as const) {
      const { registry, context, calls } = setup({ bookmarks });
      const shown = context();
      const [left, right] = shown.workspace.panels;
      const workspace: WorkspaceState = {
        ...shown.workspace,
        panels: [{ ...left, tabs: [tabWithoutListing("l1", movies)] }, right],
      };
      expect(registry.isEnabled(other, { ...shown, workspace })).toBe(false);
      await registry.execute(runs, { ...shown, workspace });
      expect(calls).toEqual([call]);
    }
  });

  it("need a folder: the roots overview cannot be bookmarked", () => {
    const roots = setup({ location: null });
    expect(roots.registry.isEnabled("bookmark.add", roots.context())).toBe(false);
    expect(roots.registry.isEnabled("bookmark.remove", roots.context())).toBe(false);
  });

  it("open a hotlist bookmark in the active tab, or in a new tab when that one is locked", async () => {
    const bookmarks = [{ path: music }];
    const plain = setup({ bookmarks });
    expect(plain.registry.isEnabled("bookmark.open", plain.context())).toBe(false);
    await plain.registry.execute("bookmark.open", plain.context(music));
    expect(folderIn(plain.workspace().panels[0].tabs[0]).location).toEqual(music);

    const locked = setup({ bookmarks });
    locked.context().dispatch({ type: "setLocked", tabId: "l1", locked: true });
    await locked.registry.execute("bookmark.open", locked.context(music));
    const panel = locked.workspace().panels[0];
    expect(panel.tabs.map(folderOf)).toEqual([movies, music]);
    expect(panel.activeTabId).toBe("n1");
  });

  it("remove the target bookmark and open the hotlist", async () => {
    const { registry, calls, context } = setup({ bookmarks: [{ path: movies }, { path: music }] });
    await registry.execute("bookmark.removeItem", context(music));
    await registry.execute("bookmarks.hotlist", context());
    expect(calls).toEqual(["remove Music", "hotlist"]);
  });

  it("enable a row's buttons only with a target that is bookmarked", () => {
    const { registry, context } = setup({ bookmarks: [{ path: movies }, { path: music }] });
    const enabled = (target?: VfsPathDto) =>
      BOOKMARK_ROW_ITEMS.map((item) => registry.isEnabled(item.commandId, context(target)));
    expect(enabled(movies)).toEqual([true]);
    expect(enabled({ rootId: "media", segments: ["Gone"] })).toEqual([false]);
    expect(enabled()).toEqual([false]);
  });
});
