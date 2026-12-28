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
import { isSureTab, OpenedByName, openViewer, RightViewers, switchViewer, viewerData } from "./index.ts";

const PATH: VfsPathDto = { rootId: "media", segments: ["photo.log"] };
const FILE = { viewerId: "text", path: PATH, opener: "a" };

/** Panels with the tabs "a" and "b"; the content of a file is told by `tell`. */
function app(before: (context: Parameters<typeof openViewer>[0]) => void = () => undefined) {
  let state: WorkspaceState = createWorkspace({ panels: ["l", "r"], tabs: ["a", "b"] });
  let next = 0;
  const listeners = new Set<() => void>();
  const dispatch = (action: WorkspaceAction) => {
    state = workspaceReducer(state, action);
    for (const listener of listeners) listener();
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
  const right = new RightViewers({
    getState: () => state,
    subscribe: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  });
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
    unsure: () => allTabs(state).flatMap((tab) => (isSureTab(tab) ? [] : [tab.id])),
    left: () => byName.left(state),
    right: () => right.of(allTabs(state)),
    listening: () => listeners.size,
    resume: () =>
      byName.resume(() => ({
        told: promise,
        ask: () => {
          asked += 1;
        },
      })),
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

  it("tells whoever waits for it whether the viewer was the right one", async () => {
    const outcomes = await Promise.all(
      ["text", "images", undefined].map(async (told) => {
        const it = app();
        it.open();
        const right = it.right().get("v1");
        expect(it.right().get("v1")).toBe(right);
        await it.tell(told);
        return [await right, it.right().size, it.listening()];
      }),
    );
    expect(outcomes).toEqual([
      [true, 0, 0],
      [false, 0, 0],
      [false, 0, 0],
    ]);
  });

  it("keeps nothing of a tab that was closed before the answer, also when it comes back", async () => {
    const it = app();
    it.open();
    const right = it.right().get("v1");
    it.dispatch({ type: "closeTab", tabId: "v1" });
    expect([await right, it.right().size, it.listening()]).toEqual([false, 0, 0]);
    openViewer({ ...it.context(), newTabId: () => "v1" }, { ...FILE, byName: true });
    const again = it.right().get("v1");
    switchViewer(it.context(), "v1", "text");
    expect([again === right, await again]).toEqual([false, true]);
  });

  it("asks again for tabs from before a reload, once", async () => {
    const it = app((context) => void openViewer(context, { ...FILE, byName: true }));
    expect([it.unsure(), it.left()]).toEqual([["v1"], ["v1"]]);
    it.resume();
    expect([it.unsure(), it.left()]).toEqual([["v1"], []]);
    await it.tell("images");
    expect([it.views(), it.unsure()]).toEqual([["v1 images"], []]);
  });

  it("leaves a user who went on where they are, when another tab has the file", async () => {
    const it = app((context) => void openViewer(context, { ...FILE, viewerId: "images" }));
    it.open();
    it.dispatch({ type: "activateTab", tabId: "a" });
    await it.tell("images");
    expect([it.views(), it.active()]).toEqual([["v1 images"], "a"]);
  });

  it("does not leave a locked tab waiting", async () => {
    const it = app();
    it.open();
    it.dispatch({ type: "setLocked", tabId: "v1", locked: true });
    await it.tell(undefined);
    expect([it.views(), it.unsure(), it.asked()]).toEqual([["v1 text"], [], 1]);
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

  it("leaves a user who went on from a text that was open before where they are", async () => {
    const it = app((context) => void openViewer(context, FILE));
    it.open();
    it.dispatch({ type: "activateTab", tabId: "a" });
    await it.tell("images");
    expect([it.views(), it.active()]).toEqual([["v1 text"], "a"]);
  });

  it("asks nothing over the list when the user went back to it", async () => {
    const opened = app();
    opened.open();
    opened.dispatch({ type: "activateTab", tabId: "a" });
    await opened.tell(undefined);
    expect([opened.views(), opened.active(), opened.asked()]).toEqual([[], "a", 0]);

    const before = app((context) => void openViewer(context, FILE));
    before.open();
    before.dispatch({ type: "activateTab", tabId: "a" });
    await before.tell(undefined);
    expect([before.views(), before.active(), before.asked()]).toEqual([["v1 text"], "a", 0]);
  });

  it("asks about a file that was open before while the user looks at it", async () => {
    const it = app((context) => void openViewer(context, FILE));
    it.open();
    await it.tell(undefined);
    expect([it.views(), it.asked()]).toEqual([["v1 text"], 1]);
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

    // Also the one that was there: it is the user's choice then.
    const kept = app();
    kept.open();
    switchViewer(kept.context(), "v1", "text");
    expect(kept.unsure()).toEqual([]);
    await kept.tell("images");
    expect(kept.views()).toEqual(["v1 text"]);
  });
});
