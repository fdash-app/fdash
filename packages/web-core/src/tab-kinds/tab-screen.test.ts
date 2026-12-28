import { describe, expect, it } from "vitest";
import type { ScreenOption, ViewerOption } from "../plugins/viewers.ts";
import { workspaceReducer } from "../workspace/workspace.ts";
import { activeTab, createWorkspace, type WorkspaceAction } from "../workspace/workspace-state.ts";
import { saveScreenState, screenOpening, tabScreen } from "./tab-screen.ts";
import { openViewer, viewerData } from "./viewer/index.ts";

const FILE = { rootId: "media", segments: ["docs", "a.txt"] };
const SCREEN: ScreenOption = {
  id: "text.show",
  title: "Text",
  pluginId: "text",
  pluginName: "Text",
  pluginVersion: "1.0.0",
};
const VIEWER: ViewerOption = { id: "text.text", title: "Text", pluginId: "text", screen: SCREEN };

/** A workspace whose active tab is a viewer of `a.txt`. */
function viewing() {
  let workspace = createWorkspace({ panels: ["l", "r"], tabs: ["a", "b"] });
  const dispatch = (action: WorkspaceAction) => {
    workspace = workspaceReducer(workspace, action);
  };
  const folder = activeTab(workspace);
  openViewer(
    { workspace, dispatch, newTabId: () => "v", noteTabMove: () => undefined, layout: "single" },
    { viewerId: VIEWER.id, path: FILE, opener: null },
  );
  const tab = () => activeTab(workspace);
  return { folder, tab, context: () => ({ workspace, dispatch }) };
}

describe("the screen of a tab", () => {
  it("is the one its viewer names, and none for a viewer with a page or without its plugin", () => {
    const { folder, tab } = viewing();
    const by = (viewer: ViewerOption | undefined) =>
      tabScreen(tab(), { viewerOf: () => viewer, screenOf: () => undefined });
    expect(by(VIEWER)).toBe(SCREEN);
    expect(by({ id: VIEWER.id, title: "Text", pluginId: "text" })).toBeUndefined();
    expect(by(undefined)).toBeUndefined();
    expect(tabScreen(folder, { viewerOf: () => VIEWER, screenOf: () => SCREEN })).toBeUndefined();
  });

  it("is opened with its file alone, and with what it saved", () => {
    const { folder, tab, context } = viewing();
    expect(screenOpening(tab())).toEqual({ file: { path: FILE } });
    saveScreenState(context(), tab(), { line: 3 });
    expect(viewerData(tab())).toMatchObject({ path: FILE, state: { line: 3 } });
    expect(screenOpening(tab())).toEqual({ file: { path: FILE }, state: { line: 3 } });
    expect(screenOpening(folder)).toEqual({});
    expect(screenOpening(undefined)).toEqual({});
  });
});
