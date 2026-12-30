import { describe, expect, it, vi } from "vitest";
import { type UnsavedAnswer, UnsavedTabs } from "./unsaved-tabs.ts";
import { workspaceReducer } from "./workspace.ts";
import {
  allTabs,
  createWorkspace,
  DEFAULT_TAB_DEFAULTS as defaults,
  findTab,
  type WorkspaceAction,
} from "./workspace-state.ts";

/** Panels with the tabs l1, l2, l3 and r1, r2; l3 is locked. */
function setup() {
  let state = createWorkspace({ panels: ["left", "right"], tabs: ["l1", "r1"] });
  const apply = (action: WorkspaceAction) => {
    state = workspaceReducer(state, action);
  };
  for (const [panel, id] of [
    [0, "l2"],
    [0, "l3"],
    [1, "r2"],
  ] as const)
    apply({ type: "openTab", panel, id, location: null, defaults });
  apply({ type: "setLocked", tabId: "l3", locked: true });
  apply({ type: "activateTab", tabId: "l1" });
  const unsaved = new UnsavedTabs({ state: () => state, apply });
  /** Edits in the tab; its changes are gone once they are saved or discarded. */
  const edit = (tabId: string, isDone = true) => {
    const act = () =>
      vi.fn(async () => {
        await Promise.resolve();
        if (isDone) unsaved.tell(tabId, null);
        return isDone;
      });
    const changes = { save: act(), keep: vi.fn(async () => isDone), discard: act(), isKept: () => isDone };
    unsaved.tell(tabId, changes);
    return changes;
  };
  const ids = () => allTabs(state).map(({ id }) => id);
  const asked = () => unsaved.question()?.tabs.map(({ id }) => id);
  const answer = async (given: UnsavedAnswer | null) => {
    unsaved.question()?.answer(given);
    await vi.waitFor(() => expect(unsaved.question()?.isBusy).not.toBe(true));
  };
  return { unsaved, edit, ids, asked, answer, state: () => state };
}

const REPLACE: WorkspaceAction = {
  type: "replaceTabs",
  panels: [[], []],
  emptyIds: ["n1", "n2"],
  defaults,
};

describe("tabs with unsaved changes", () => {
  it("are marked while they have some", () => {
    const { unsaved, edit, state } = setup();
    edit("l2");
    expect(findTab(state(), "l2")?.unsaved).toBe(true);
    unsaved.tell("l2", null);
    expect(findTab(state(), "l2")).not.toHaveProperty("unsaved");
  });

  it("close at once when there are none, and say so", () => {
    const { unsaved, edit, ids, asked } = setup();
    edit("l1");
    const applied = vi.fn();
    unsaved.dispatch({ type: "closeTab", tabId: "l2" }, applied);
    expect(ids()).toEqual(["l1", "l3", "r1", "r2"]);
    expect(applied).toHaveBeenCalledTimes(1);
    expect(asked()).toBeUndefined();
  });

  it("are asked about by whatever would close them, with only those that would go", () => {
    for (const [action, about] of [
      [{ type: "closeTab", tabId: "l2" }, ["l2"]],
      [{ type: "closeOtherTabs", tabIds: ["r1", "l1"] }, ["l2", "r2"]],
      [{ type: "closeOtherTabs", tabIds: ["l2"] }, ["l1"]],
      // The locked one stays.
      [REPLACE, ["l1", "l2", "r2"]],
    ] as const) {
      const { unsaved, edit, ids, asked } = setup();
      for (const id of ["l1", "l2", "l3", "r2"]) edit(id);
      const applied = vi.fn();
      unsaved.dispatch(action, applied);
      expect(asked()).toEqual(about);
      expect(ids()).toEqual(["l1", "l2", "l3", "r1", "r2"]);
      expect(applied).not.toHaveBeenCalled();
    }
  });

  it("stay when the user goes back", async () => {
    const { unsaved, edit, ids, asked, answer, state } = setup();
    const { save, discard } = edit("l2");
    const applied = vi.fn();
    unsaved.dispatch({ type: "closeTab", tabId: "l2" }, applied);
    await answer(null);
    expect(asked()).toBeUndefined();
    expect(ids()).toContain("l2");
    expect(findTab(state(), "l2")?.unsaved).toBe(true);
    expect([save, discard, applied].map((each) => each.mock.calls.length)).toEqual([0, 0, 0]);
  });

  it("close and leave the changes where they are to keep them for later", async () => {
    const { unsaved, edit, ids, answer } = setup();
    const { save, keep, discard } = edit("l2");
    const applied = vi.fn();
    unsaved.dispatch({ type: "closeTab", tabId: "l2" }, applied);
    await answer("keep");
    expect(ids()).not.toContain("l2");
    expect([save, keep, discard, applied].map((each) => each.mock.calls.length)).toEqual([0, 1, 0, 1]);
  });

  it("stay when they cannot be kept, as while fdash is not reached", async () => {
    const { unsaved, edit, ids, answer } = setup();
    edit("l2", false);
    unsaved.dispatch({ type: "closeTab", tabId: "l2" });
    await answer("keep");
    expect(ids()).toContain("l2");
  });

  it.each(["save", "discard"] as const)("close once each of them could %s", async (given) => {
    const { unsaved, edit, ids, answer } = setup();
    const changes = [edit("l2"), edit("r2")];
    unsaved.dispatch({ type: "closeOtherTabs", tabIds: ["r1", "l1"] });
    await answer(given);
    expect(ids()).toEqual(["l1", "l3", "r1"]);
    for (const each of changes) {
      expect(each[given]).toHaveBeenCalledTimes(1);
      expect(each[given === "save" ? "discard" : "save"]).not.toHaveBeenCalled();
    }
  });

  it("all stay when one could not be saved", async () => {
    const { unsaved, edit, ids, asked, answer, state } = setup();
    edit("l2");
    edit("r2", false);
    unsaved.dispatch({ type: "closeOtherTabs", tabIds: ["r1", "l1"] });
    await answer("save");
    expect(ids()).toEqual(["l1", "l2", "l3", "r1", "r2"]);
    expect(asked()).toBeUndefined();
    expect(findTab(state(), "r2")?.unsaved).toBe(true);
  });

  it("say whether their tab can go to another window, which has only what is kept", async () => {
    const { unsaved, edit } = setup();
    expect([await unsaved.keep("l2"), unsaved.isKept("l2")]).toEqual([true, true]);
    const changes = edit("l2", false);
    expect([await unsaved.keep("l2"), unsaved.isKept("l2")]).toEqual([false, false]);
    expect(changes.keep).toHaveBeenCalledTimes(1);
  });

  it("are asked about again when something was typed while they were saved", async () => {
    const { unsaved, ids, asked, answer } = setup();
    // What is saved is not the last that was typed.
    const done = () => Promise.resolve(true);
    unsaved.tell("l2", { save: done, keep: done, discard: done, isKept: () => true });
    unsaved.dispatch({ type: "closeTab", tabId: "l2" });
    await answer("save");
    expect(asked()).toEqual(["l2"]);
    expect(ids()).toContain("l2");
  });

  it("are asked about once: a second close meanwhile, or a second answer, does nothing", async () => {
    const { unsaved, edit, ids, asked, answer } = setup();
    const { save } = edit("l2");
    edit("r2");
    unsaved.dispatch({ type: "closeTab", tabId: "l2" });
    unsaved.dispatch({ type: "closeTab", tabId: "r2" });
    expect(asked()).toEqual(["l2"]);
    const question = unsaved.question();
    question?.answer("save");
    question?.answer("keep");
    await answer("save");
    expect(save).toHaveBeenCalledTimes(1);
    expect(ids()).toEqual(["l1", "l3", "r1", "r2"]);
  });

  it("go to a window of their own unasked, and close with their window after the question", async () => {
    const { unsaved, edit, asked, answer, state } = setup();
    edit("l2");
    unsaved.dispatch({ type: "detachTab", tabId: "l2", windowId: "w" });
    expect(asked()).toBeUndefined();
    expect(state().detached[0]?.tab).not.toHaveProperty("unsaved");

    const close = vi.fn();
    edit("r2");
    unsaved.closeWindow(close);
    expect(asked()).toEqual(["r2"]);
    expect(close).not.toHaveBeenCalled();
    await answer("discard");
    expect(close).toHaveBeenCalledTimes(1);
  });

  it("are not marked in a copy, nor when Undo brings a closed one back", async () => {
    const { unsaved, edit, answer, state } = setup();
    edit("l2");
    edit("l3");
    unsaved.dispatch({ type: "duplicateTab", tabId: "l2", id: "copy" });
    expect(findTab(state(), "copy")).not.toHaveProperty("unsaved");
    const { panels, activePanel } = state();
    unsaved.dispatch(REPLACE);
    await answer("keep");
    unsaved.dispatch({ type: "restoreTabs", panels, activePanel });
    expect(findTab(state(), "l2")).not.toHaveProperty("unsaved");
    // The locked one was there all the time.
    expect(findTab(state(), "l3")?.unsaved).toBe(true);
  });
});
