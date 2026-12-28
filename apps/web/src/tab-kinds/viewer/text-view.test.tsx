// @vitest-environment happy-dom

import type { PluginSettingsResponseDto, TextSpanDto, ViewState } from "@fdash-app/contracts";
import {
  activeTab,
  type CoreClient,
  openViewer,
  switchViewer,
  type ViewerData,
  viewerData,
} from "@fdash-app/web-core";
import { cleanup, fireEvent, screen } from "@testing-library/react";
import { act } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ViewersProvider, type ViewersView } from "../../features/viewers/viewers-context.ts";
import { WorkspaceStore } from "../../features/workspace/workspace-store.ts";
import { FakeTextLogic } from "../../test-support/fake-text-logic.ts";
import { renderWithApp } from "../../test-support/render.tsx";
import { TextView } from "./text-view.tsx";

const TEXT = "text-viewer.text";
const NO_SETTINGS: PluginSettingsResponseDto = {
  revision: 1,
  schema: {
    type: "object",
    properties: {
      wordWrap: { type: "boolean", default: true },
      lineNumbers: { type: "boolean", default: false },
    },
  },
  values: {},
  sets: { phone: {} },
  secrets: {},
};

/** Closes the tab of the last text, which would be kept for the next one. */
let closeTab: () => void = () => undefined;

afterEach(() => {
  cleanup();
  closeTab();
});

/** The text of notes.txt in the panel of a tab. */
async function show(
  options: Partial<ViewersView> = {},
  state: ViewState = null,
  client?: Partial<CoreClient>,
  isGuess = false,
) {
  const logics = FakeTextLogic.install();
  const store = new WorkspaceStore();
  const { getState: workspace, dispatch, newTabId } = store;
  openViewer(
    { workspace: workspace(), dispatch, newTabId, noteTabMove: () => undefined, layout: "dual" },
    {
      viewerId: TEXT,
      path: { rootId: "media", segments: ["notes.txt"] },
      opener: null,
      ...(isGuess ? { byName: true as const } : {}),
    },
  );
  const tab = activeTab(workspace());
  let tabs = new Set([tab.id]);
  const listeners = new Set<() => void>();
  const view: ViewersView = {
    loaded: true,
    viewerOf: () => undefined,
    pageOf: () => undefined,
    run: () => undefined,
    commandOn: () => undefined,
    formats: { size: (bytes) => `${String(bytes)} B`, count: String },
    hasTab: (id) => tabs.has(id),
    onTabs: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    keepPlace: () => undefined,
    textPlace: () => ({ path: null, byte: 0, keep: () => undefined }),
    ...options,
  };
  const ui = () => (
    <ViewersProvider value={view}>
      <TextView
        tab={activeTab(workspace())}
        form="panel"
        active
        focusToken={1}
        data={{ ...(viewerData(tab) as ViewerData), state }}
      />
    </ViewersProvider>
  );
  const { rerender } = renderWithApp(
    ui(),
    client ?? { getPluginSettings: async () => ({ ok: false, error: { kind: "network", message: "none" } }) },
  );
  if (!isGuess && client === undefined) await screen.findByRole("document", { name: "notes.txt" });
  const newest = () => logics.at(-1) ?? new FakeTextLogic();
  closeTab = () => {
    tabs = new Set();
    for (const listener of listeners) listener();
  };
  const agree = () => {
    switchViewer({ workspace: workspace(), dispatch }, tab.id, TEXT);
    rerender(ui());
  };
  return { logics, newest, agree };
}

const text = (): HTMLElement => screen.getByRole("document", { name: "notes.txt" });

describe("TextView", () => {
  it("shows the lines of the logic and takes the focus", async () => {
    await show();
    expect(text().textContent).toBe("one\ntwo");
    expect(text().ownerDocument.activeElement).toBe(text());
  });

  it("reads the text while its type is asked for, and shows it once it is known", async () => {
    const { logics, agree } = await show({}, null, undefined, true);
    await vi.waitFor(() => expect(logics).toHaveLength(1));
    expect(logics[0]?.told[0]).toMatchObject({ tell: "open", path: "/media/notes.txt" });
    expect(screen.queryByRole("document")).toBeNull();
    // The place of the text has the focus, not a button that the next key would press.
    const place = screen.getByRole("group", { name: "notes.txt" });
    expect(place.ownerDocument.activeElement).toBe(place);
    expect(screen.getByRole("status").textContent).toBe("");
    await vi.waitFor(() => expect(screen.getByRole("status").textContent).toBe("Loading…"));
    agree();
    expect(text().textContent).toBe("one\ntwo");
    expect(text().ownerDocument.activeElement).toBe(text());
    expect(logics).toHaveLength(1);
  });

  it("reads the text while its settings are asked for, and shows it as they say", async () => {
    const settings = Promise.withResolvers<Awaited<ReturnType<CoreClient["getPluginSettings"]>>>();
    const { logics } = await show({}, null, { getPluginSettings: () => settings.promise });
    await vi.waitFor(() => expect(logics).toHaveLength(1));
    expect(screen.queryByRole("document")).toBeNull();
    settings.resolve({ ok: true, value: { ...NO_SETTINGS, values: { wordWrap: false } } });
    await screen.findByRole("document", { name: "notes.txt" });
    expect(logics[0]?.told[1]).toEqual({
      tell: "options",
      options: { wordWrap: false, lineNumbers: false },
    });
  });

  it("says why the logic failed, and Retry begins with a new one", async () => {
    const { logics, newest } = await show({
      commandOn: () => ({ titleKey: "commands.tab.detach", icon: "detachTab" }),
    });
    const reported = vi.fn();
    vi.stubGlobal("reportError", reported);
    newest().isBroken = true;
    fireEvent.keyDown(text(), { key: "End", code: "End" });
    expect(screen.queryByRole("document")).toBeNull();
    expect(screen.getByRole("region", { name: "notes.txt" }).textContent).toContain(
      "The text viewer does not work: RuntimeError: unreachable",
    );
    expect(reported).toHaveBeenCalledTimes(1);
    // Not a button of the header, which a key that is still held would press.
    const heading = screen.getByRole("heading", { name: "notes.txt" });
    expect(heading.ownerDocument.activeElement).toBe(heading);
    fireEvent.click(screen.getByRole("button", { name: "Retry" }));
    await screen.findByRole("document", { name: "notes.txt" });
    expect(logics).toHaveLength(2);
    expect(text().textContent).toBe("one\ntwo");
    await vi.waitFor(() => expect(text().ownerDocument.activeElement).toBe(text()));
  });

  it("gives the focus to the text when Retry goes away under it", async () => {
    const { newest } = await show();
    const { frame } = newest().view;
    const tell = (note: typeof frame.note) => {
      newest().view = { ...newest().view, frame: { ...frame, note } };
    };
    tell({ said: { key: "changed", values: {} }, isFailure: true });
    fireEvent.keyDown(text(), { key: "End", code: "End" });
    const retry = screen.getByRole("button", { name: "Retry" });
    act(() => retry.focus());
    tell(null);
    fireEvent.click(retry);
    expect(retry.isConnected).toBe(false);
    expect(text().ownerDocument.activeElement).toBe(text());
  });

  it("leaves the text with Tab where no other panel is, and copies without the app", async () => {
    const { newest } = await show();
    const outside = vi.fn();
    const { ownerDocument } = text();
    ownerDocument.body.addEventListener("keydown", outside);
    fireEvent.keyDown(text(), { key: "c", code: "KeyC", ctrlKey: true });
    fireEvent.keyDown(text(), { key: "Tab", code: "Tab" });
    ownerDocument.body.removeEventListener("keydown", outside);
    expect(outside).not.toHaveBeenCalled();
    expect(ownerDocument.activeElement).toBe(screen.getByRole("heading", { name: "notes.txt" }));
    expect(newest().told).not.toContainEqual(expect.objectContaining({ chord: "Tab" }));
  });

  it("rests in a window that nobody sees, and goes on when it is seen again", async () => {
    const { newest } = await show();
    const { ownerDocument } = text();
    const visibility = vi.spyOn(ownerDocument, "visibilityState", "get").mockReturnValue("hidden");
    act(() => void ownerDocument.dispatchEvent(new Event("visibilitychange")));
    const told = newest().told.map(({ tell }) => tell);
    expect(told.at(-1)).toBe("left");
    visibility.mockReturnValue("visible");
    newest().view = { ...newest().view, blocks: [] };
    act(() => void ownerDocument.dispatchEvent(new Event("visibilitychange")));
    expect(text().textContent).toBe("");
  });

  it.each([
    [{ byte: 42 }, 42],
    [{ byte: -1 }, 0],
    [{ byte: "42" }, 0],
    [["byte"], 0],
    [null, 0],
  ])("begins at the place kept as %j", async (state, byte) => {
    const { newest } = await show({}, state);
    expect(newest().told[0]).toMatchObject({ tell: "open", byte, path: "/media/notes.txt" });
  });

  it("switches an option at once, and back with a word when it cannot be saved", async () => {
    const { newest } = await show();
    newest().view = { ...newest().view, asks: [{ ask: "toggle", option: "wordWrap" }] };
    fireEvent.keyDown(text(), { key: "z", code: "KeyZ", altKey: true });
    await vi.waitFor(() => expect(newest().told).toContainEqual({ tell: "notSaved" }));
    const told = newest().told.filter(({ tell }) => tell === "options");
    expect(told.slice(-2)).toEqual(
      [false, true].map((wordWrap) => ({ tell: "options", options: { wordWrap, lineNumbers: false } })),
    );
  });

  it("ends the logic with its tab", async () => {
    const { newest } = await show();
    closeTab();
    const count = newest().told.length;
    fireEvent.keyDown(text(), { key: "End", code: "End" });
    expect(newest().told).toHaveLength(count);
  });

  it("tells the logic what the user selects in the document, and nothing twice", async () => {
    const { newest } = await show();
    const { ownerDocument } = text();
    const line = ownerDocument.createTreeWalker(text(), NodeFilter.SHOW_TEXT).nextNode();
    if (!line) throw new Error("There is no line");
    ownerDocument.getSelection()?.setBaseAndExtent(line, 1, line, 3);
    ownerDocument.dispatchEvent(new Event("selectionchange"));
    ownerDocument.dispatchEvent(new Event("selectionchange"));
    const span: TextSpanDto = {
      from: { block: 1, line: 0, unit: 1 },
      to: { block: 1, line: 0, unit: 3 },
    };
    const selected = newest().told.filter(({ tell }) => tell === "selected");
    expect(selected).toEqual([{ tell: "selected", span }]);
  });
});
