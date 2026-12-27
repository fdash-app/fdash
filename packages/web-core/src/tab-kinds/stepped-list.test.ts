import { describe, expect, it } from "vitest";
import { workspaceReducer } from "../workspace/workspace.ts";
import {
  createWorkspace,
  DEFAULT_TAB_DEFAULTS,
  type TabDefaults,
  type WorkspaceAction,
} from "../workspace/workspace-state.ts";
import { steppedList } from "./stepped-list.ts";
import { openViewer } from "./viewer/index.ts";

const PHOTOS = { rootId: "media", segments: ["photos"] };
const NEW_TABS: TabDefaults = {
  ...DEFAULT_TAB_DEFAULTS,
  sort: { key: "mtime", dir: "desc" },
  showHidden: true,
};
const AS_A_NEW_TAB = { folder: PHOTOS, sort: NEW_TABS.sort, showHidden: true, tab: null };

/** The tab "a" lists the photos by size; the viewer "v" was opened from `opener`. */
function viewing(opener: string | null) {
  let state = createWorkspace({ panels: ["l", "r"], tabs: ["a", "b"] });
  const dispatch = (action: WorkspaceAction) => {
    state = workspaceReducer(state, action);
  };
  dispatch({ type: "navigate", location: PHOTOS });
  dispatch({ type: "setSort", sort: { key: "size", dir: "desc" } });
  openViewer(
    { workspace: state, dispatch, newTabId: () => "v", noteTabMove: () => undefined, layout: "dual" },
    { viewerId: "image", path: { ...PHOTOS, segments: ["photos", "a.png"] }, opener },
  );
  return { dispatch, list: () => steppedList(state, "v", NEW_TABS) };
}

describe("steppedList", () => {
  it("is the list the viewer was opened from, as it is now", () => {
    const { dispatch, list } = viewing("a");
    expect(list()).toMatchObject({
      ...{ folder: PHOTOS, sort: { key: "size", dir: "desc" }, showHidden: false },
      tab: { id: "a" },
    });
    dispatch({ type: "activateTab", tabId: "a" });
    dispatch({ type: "setSort", sort: { key: "ext", dir: "asc" } });
    expect(list()?.sort).toEqual({ key: "ext", dir: "asc" });
  });

  it("is the folder as in a new tab when that tab is gone, shows another folder or never was", () => {
    expect(viewing(null).list()).toEqual(AS_A_NEW_TAB);
    expect(viewing("gone").list()).toEqual(AS_A_NEW_TAB);
    const { dispatch, list } = viewing("a");
    dispatch({ type: "activateTab", tabId: "a" });
    dispatch({ type: "navigate", location: { rootId: "media", segments: [] } });
    expect(list()).toEqual(AS_A_NEW_TAB);
  });

  it("is none for a tab that is no viewer", () => {
    const workspace = createWorkspace({ panels: ["l", "r"], tabs: ["a", "b"] });
    expect(steppedList(workspace, "a", NEW_TABS)).toBeUndefined();
  });
});
