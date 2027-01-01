import { describe, expect, it } from "vitest";
import { folderIn } from "../testing/index.ts";
import { workspaceReducer } from "../workspace/workspace.ts";
import {
  activeTab,
  createWorkspace,
  type TabLocation,
  type WorkspaceAction,
} from "../workspace/workspace-state.ts";
import { chooseCrumb } from "./navigation.ts";

const movies = { rootId: "media", segments: ["Movies"] };
const alien = { rootId: "media", segments: ["Movies", "Alien"] };
const mount = { providerId: "zip", source: { rootId: "media", segments: ["Movies", "pack.zip"] } };
const archiveRoot = { rootId: "media", segments: [], mount };
const inArchive = { rootId: "media", segments: ["docs"], mount };

/** A workspace that went through `locations` in the left panel, with its actions. */
function setup(...locations: TabLocation[]) {
  let state = createWorkspace({ panels: ["l", "r"], tabs: ["l1", "r1"] });
  const dispatch = (action: WorkspaceAction) => {
    state = workspaceReducer(state, action);
  };
  for (const location of locations) dispatch({ type: "navigate", location });
  const choose = (location: TabLocation) =>
    chooseCrumb(
      {
        get workspace() {
          return state;
        },
        dispatch,
        newTabId: () => "new",
        tabDefaults: { sort: { key: "name", dir: "asc" }, viewMode: "details", showHidden: false },
        noteTabMove: () => undefined,
      },
      0,
      location,
    );
  return { choose, dispatch, state: () => state, folder: () => folderIn(activeTab(state)) };
}

describe("choosing a crumb of the path row", () => {
  it("opens the folder of a crumb above, which keeps the deeper ones", () => {
    const at = setup(alien);
    at.choose(movies);
    expect(at.folder()).toMatchObject({ location: movies, trail: alien });
  });

  it("drops the deeper crumbs from the crumb of the folder shown, and changes nothing else", () => {
    const at = setup(alien, movies);
    at.dispatch({ type: "setCursor", name: "a.mkv" });
    at.dispatch({ type: "select", names: ["b.mkv"], mode: "add" });
    const before = at.folder();
    at.choose(movies);
    expect(at.folder()).toEqual({ ...before, trail: movies });
  });

  it("changes nothing with nothing below the folder shown", () => {
    const at = setup(alien);
    const before = at.state();
    at.choose(alien);
    expect(at.state()).toBe(before);
  });

  it("opens no tab from a locked one with nothing below the folder shown", () => {
    const at = setup(alien);
    at.dispatch({ type: "setLocked", tabId: "l1", locked: true });
    const before = at.state();
    at.choose(alien);
    expect(at.state()).toBe(before);
  });

  it("drops them in a locked tab too, without a new tab", () => {
    const at = setup(alien, movies);
    at.dispatch({ type: "setLocked", tabId: "l1", locked: true });
    at.choose(movies);
    expect(at.state().panels[0].tabs).toHaveLength(1);
    expect(at.folder()).toMatchObject({ location: movies, trail: movies });
  });

  it("does the same inside a mounted archive and on the roots overview", () => {
    const archive = setup(inArchive, archiveRoot);
    archive.choose(archiveRoot);
    expect(archive.folder()).toMatchObject({ location: archiveRoot, trail: archiveRoot });
    const overview = setup(alien, null);
    overview.choose(null);
    expect(overview.folder()).toMatchObject({ location: null, trail: null });
  });

  it("acts on the panel whose row it is, which becomes the active one", () => {
    const at = setup(alien, movies);
    at.dispatch({ type: "focusPanel", panel: 1 });
    at.choose(movies);
    expect(at.state().activePanel).toBe(0);
    expect(at.folder().trail).toEqual(movies);
  });
});
