// @vitest-environment happy-dom
import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { WorkspaceStore } from "../features/workspace/workspace-store.ts";
import { renderWithApp } from "../test-support/render.tsx";
import { UnsavedDialog } from "./unsaved-dialog.tsx";

afterEach(cleanup);

/** Two tabs in the first panel, `Movies` and `Music`, both with changes that are not saved. */
function setup() {
  const store = new WorkspaceStore();
  const first = store.getState().panels[0].activeTabId;
  store.dispatch({ type: "navigate", location: { rootId: "media", segments: ["Movies"] } });
  const second = store.newTabId();
  store.dispatch({
    type: "openTab",
    panel: 0,
    id: second,
    location: { rootId: "media", segments: ["Music"] },
    defaults: store.tabDefaults,
  });
  const acts = [first, second].map((tabId) => {
    const changes = {
      save: vi.fn(() => Promise.resolve(false)),
      keep: vi.fn(() => Promise.resolve(true)),
      discard: vi.fn(() => Promise.resolve(true)),
      isKept: () => true,
    };
    changes.discard.mockImplementation(() => {
      store.unsaved.tell(tabId, null);
      return Promise.resolve(true);
    });
    store.unsaved.tell(tabId, changes);
    return changes;
  });
  renderWithApp(<UnsavedDialog store={store} roots={[]} />);
  const tabs = () => store.getState().panels[0].tabs.map(({ id }) => id);
  return { store, first, second, acts, tabs };
}

const press = (name: string) => fireEvent.click(screen.getByRole("button", { name }));
const dialog = () => screen.queryByRole("dialog", { name: "Save the changes?" });

describe("the question about unsaved changes", () => {
  it("names the tab and closes it once its changes are discarded", async () => {
    const { store, first, second, acts, tabs } = setup();
    expect(dialog()).toBeNull();
    act(() => store.dispatch({ type: "closeTab", tabId: second }));
    expect(dialog()?.textContent).toContain("“Music”");
    const save = screen.getByRole("button", { name: "Save" });
    expect(save.ownerDocument.activeElement).toBe(save);
    press("Discard");
    await waitFor(() => expect(dialog()).toBeNull());
    expect(tabs()).toEqual([first]);
    expect(acts[1]?.discard).toHaveBeenCalledTimes(1);
  });

  it("goes and leaves the tab when it could not be saved, and when it is closed", async () => {
    const { store, first, second, tabs } = setup();
    act(() => store.dispatch({ type: "closeTab", tabId: second }));
    press("Save");
    await waitFor(() => expect(dialog()).toBeNull());
    act(() => store.dispatch({ type: "closeTab", tabId: second }));
    fireEvent.keyDown(screen.getByRole("button", { name: "Save" }), { key: "Escape" });
    await waitFor(() => expect(dialog()).toBeNull());
    expect(tabs()).toEqual([first, second]);
  });

  it("lists the tabs when several would close, and keeps their changes for later", async () => {
    const { store, acts, tabs } = setup();
    const added = store.newTabId();
    store.dispatch({ type: "openTab", panel: 0, id: added, location: null, defaults: store.tabDefaults });
    act(() => store.dispatch({ type: "closeOtherTabs", tabIds: [added] }));
    expect(screen.getAllByRole("listitem").map(({ textContent }) => textContent)).toEqual([
      "Movies",
      "Music",
    ]);
    press("Keep for later");
    await waitFor(() => expect(dialog()).toBeNull());
    expect(tabs()).toEqual([added]);
    for (const { save, discard } of acts) {
      expect(save).not.toHaveBeenCalled();
      expect(discard).not.toHaveBeenCalled();
    }
  });
});
