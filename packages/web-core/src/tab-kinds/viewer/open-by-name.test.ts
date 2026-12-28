import type { VfsPathDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { workspaceReducer } from "../../workspace/workspace.ts";
import {
  activeTab,
  allTabs,
  createWorkspace,
  type WorkspaceAction,
  type WorkspaceState,
} from "../../workspace/workspace-state.ts";
import { OpenedByName, openViewer, switchViewer, viewerData } from "./index.ts";

const PATH: VfsPathDto = { rootId: "media", segments: ["photo.log"] };
const FILE = { viewerId: "text", path: PATH, opener: "a" };

/** Panels with the tabs "a" and "b"; the content of a file is told by `tell`. */
function app(before: (context: Parameters<typeof openViewer>[0]) => void = () => undefined) {
  let state: WorkspaceState = createWorkspace({ panels: ["l", "r"], tabs: ["a", "b"] });
  let next = 0;
  const dispatch = (action: WorkspaceAction) => {
    state = workspaceReducer(state, action);
  };
  const context = () => ({
    workspace: state,
    dispatch,
    newTabId: () => `v${++next}`,
    noteTabMove: () => undefined,
    layout: "dual" as const,
  });
  before(context());
  const byName = new OpenedByName(context);
  const { promise, resolve } = Promise.withResolvers<string | undefined>();
  let asked = 0;
  const views = () =>
    allTabs(state).flatMap((tab) => {
      const data = viewerData(tab);
      return data === undefined ? [] : [`${tab.id} ${data.viewerId}`];
    });
  return {
    context,
    dispatch,
    byName,
    views,
    active: () => activeTab(state).id,
    asked: () => asked,
    unsure: () => [...byName.unsure()],
    open: () =>
      byName.open({
        file: FILE,
        told: promise,
        ask: () => {
          asked += 1;
        },
      }),
    tell: async (viewerId: string | undefined) => {
      resolve(viewerId);
      await promise;
      await Promise.resolve();
    },
  };
}

describe("opening a file by its name", () => {
  it("makes the tab at once, unsure until its content tells the same", async () => {
    const it = app();
    it.open();
    expect([it.views(), it.active(), it.unsure()]).toEqual([["v1 text"], "v1", ["v1"]]);
    await it.tell("text");
    expect([it.views(), it.unsure(), it.asked()]).toEqual([["v1 text"], [], 0]);
  });

  it("is unsure before the tab is there, and says each change", async () => {
    const it = app();
    const seen: unknown[] = [];
    it.byName.subscribe(() => seen.push([it.views(), it.unsure()]));
    it.open();
    await it.tell("images");
    expect(seen).toEqual([
      [[], ["v1"]],
      [["v1 images"], []],
    ]);
  });

  it("asks when no viewer opens what the content is, back where the file was opened", async () => {
    const it = app();
    it.open();
    await it.tell(undefined);
    expect([it.views(), it.active(), it.unsure(), it.asked()]).toEqual([[], "a", [], 1]);
  });

  it("shows the tab that has the file in the right viewer already", async () => {
    const it = app((context) => void openViewer(context, { ...FILE, viewerId: "images" }));
    it.open();
    expect(it.views()).toEqual(["v1 images", "v2 text"]);
    await it.tell("images");
    expect([it.views(), it.active()]).toEqual([["v1 images"], "v1"]);
  });

  it("leaves a text that was open before as it is, and opens the right viewer beside it", async () => {
    const it = app((context) => void openViewer(context, FILE));
    it.open();
    expect([it.views(), it.unsure()]).toEqual([["v1 text"], []]);
    await it.tell("images");
    expect(it.views().map((view) => view.split(" ")[1])).toEqual(["text", "images"]);
  });

  it("does nothing more when the user closed the tab or chose a viewer meanwhile", async () => {
    const closed = app();
    closed.open();
    closed.dispatch({ type: "closeTab", tabId: "v1" });
    await closed.tell(undefined);
    expect([closed.views(), closed.unsure(), closed.asked()]).toEqual([[], [], 0]);

    const changed = app();
    changed.open();
    switchViewer(changed.context(), "v1", "log");
    await changed.tell("images");
    expect([changed.views(), changed.unsure()]).toEqual([["v1 log"], []]);
  });
});
