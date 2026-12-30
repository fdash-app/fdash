import type { PluginDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { functionKeyItems } from "../../commands/bar-items.ts";
import type { BrowseContext } from "../../commands/browse-context.ts";
import { CommandRegistry } from "../../commands/command-registry.ts";
import type { ViewerControls } from "../../commands/viewer-controls.ts";
import { buildKeymap, DEFAULT_DESKTOP_KEYMAP } from "../../keymap/keymap.ts";
import { pageKeys } from "../../keymap/page-keys.ts";
import type { Row } from "../../listing/listing-view.ts";
import { VIEWER_COMMANDS } from "../../plugins/viewer-commands.ts";
import { hasEditors, openerKindOf } from "../../plugins/viewers.ts";
import { fakeBrowseContext } from "../../testing/index.ts";
import { workspaceReducer } from "../../workspace/workspace.ts";
import {
  activeTab,
  createWorkspace,
  type WorkspaceAction,
  type WorkspaceState,
} from "../../workspace/workspace-state.ts";
import { DETACHED_VIEWER_COMMANDS } from "./commands.ts";
import { openViewer, viewerData } from "./index.ts";

const ROW = {
  name: { kind: "utf8", text: "a.txt" },
  displayName: "a.txt",
  kind: "file",
  path: { rootId: "media", segments: ["a.txt"] },
} as unknown as Row;

const editor = { id: "write.edit", title: "Edit", screen: "write.screen" };
const PLUGINS = [{ id: "write", status: "enabled", editors: [editor] }] as unknown as readonly PluginDto[];

/** A list with one file, and what the commands ask of the viewers. */
function app(plugins: readonly PluginDto[] = PLUGINS) {
  let state: WorkspaceState = createWorkspace({ panels: ["l", "r"], tabs: ["a", "b"] });
  const asked: string[] = [];
  const dispatch = (action: WorkspaceAction) => {
    state = workspaceReducer(state, action);
  };
  const viewers: ViewerControls = {
    count: (_file, of = "viewers") => (of === "viewers" || hasEditors(plugins) ? 1 : 0),
    kindOf: (id) => openerKindOf(plugins, id),
    hasEditors: hasEditors(plugins),
    view: (_file, of) => void asked.push(`view ${of}`),
    switchTo: (_file, tabId, of) => void asked.push(`switch ${tabId} ${of}`),
    chooseViewer: () => undefined,
  };
  const context = (): BrowseContext =>
    fakeBrowseContext({ workspace: state, dispatch, viewers, rowsOf: () => [ROW] });
  const registry = new CommandRegistry<BrowseContext>();
  for (const command of VIEWER_COMMANDS) registry.register(command);
  dispatch({ type: "setCursor", name: ROW.name });
  return {
    registry,
    context,
    asked,
    run: (id: string) => registry.execute(id, context()),
    keys: () =>
      functionKeyItems(
        (id) => registry.isEnabled(id, context()),
        (id) => registry.isOffered(id, context()),
      ).map((item) => item.commandId),
    openTab: (viewerId: string) =>
      openViewer(
        { ...context(), newTabId: () => "v", noteTabMove: () => undefined, layout: "dual" },
        { viewerId, path: ROW.path, opener: "a" },
      ),
    tab: () => activeTab(state),
  };
}

describe("Edit without an editor", () => {
  it("is not in the function keys and does nothing", async () => {
    const it = app([]);
    expect(it.keys()).not.toContain("entry.edit");
    expect(await it.run("entry.edit")).toMatchObject({ status: "disabled" });
    expect(it.asked).toEqual([]);
  });
});

describe("Edit with an editor", () => {
  it("is a function key after View, and opens the file of the list", async () => {
    const it = app();
    expect(it.keys()).toEqual(["entry.view", "entry.edit"]);
    await it.run("entry.edit");
    expect(it.asked).toEqual(["view editors"]);
  });

  it("puts the editor in a viewer's tab, and View puts the viewer back", async () => {
    const viewing = app();
    viewing.openTab("see.view");
    await viewing.run("entry.edit");
    expect(viewing.asked).toEqual(["switch v editors"]);
    const editing = app();
    editing.openTab("write.edit");
    await editing.run("entry.view");
    expect(editing.asked).toEqual(["switch v viewers"]);
  });

  it("goes back from the tab with the key of what it shows, and leaves the tab open", async () => {
    for (const [viewerId, command] of [
      ["write.edit", "entry.edit"],
      ["see.view", "entry.view"],
    ] as const) {
      const it = app();
      it.openTab(viewerId);
      const tab = it.tab().id;
      await it.run(command);
      expect([it.tab().id === tab, viewerData(it.tab()), it.asked]).toEqual([false, undefined, []]);
    }
  });

  it("has its keys in a tab as the user set them: a key given to another command stays that command's", () => {
    const it = app();
    it.openTab("see.view");
    const keys = (overrides: Record<string, string[]>, canRun = true) =>
      pageKeys(it.tab(), buildKeymap(DEFAULT_DESKTOP_KEYMAP, overrides), () => canRun);
    expect(keys({}).get("F4")).toBe("entry.edit");
    expect(keys({ "tab.close": ["F4"] }).get("F4")).toBe("tab.close");
    expect(keys({ "entry.edit": ["Alt+E"] }).get("Alt+E")).toBe("entry.edit");
    // Where it cannot run, the page keeps the key.
    expect(keys({}, false).has("F4")).toBe(false);
  });

  it("is in a window of its own without a list to go back to", async () => {
    const it = app();
    it.openTab("write.edit");
    const at = it.context();
    for (const command of DETACHED_VIEWER_COMMANDS) void command.run(at);
    expect(it.asked).toEqual(["switch v viewers"]);
  });
});
