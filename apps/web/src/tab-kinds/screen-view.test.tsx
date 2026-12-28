// @vitest-environment happy-dom
import type { ScreenElement, ScreenMessage } from "@fdash-app/contracts";
import {
  activeTab,
  buildKeymap,
  OpenScreens,
  openViewer,
  type ScreenClient,
  type ScreenOption,
  type ScreenPhase,
  ScreenSession,
  type ScreenSnapshot,
  switchViewer,
  type TabState,
  type ViewerOption,
} from "@fdash-app/web-core";
import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FrameDesk } from "../features/frames/frame-desk.ts";
import { FrameDeskProvider } from "../features/frames/frame-desk-context.ts";
import { ScreensProvider } from "../features/screens/screens-context.ts";
import { ViewersProvider } from "../features/viewers/viewers-context.ts";
import { WorkspaceStore } from "../features/workspace/workspace-store.ts";
import { renderWithApp } from "../test-support/render.tsx";
import { ViewerView } from "./viewer/viewer-view.tsx";

beforeEach(() => {
  vi.useFakeTimers();
  // As wide as a panel, so that a toolbar keeps its buttons.
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(800);
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const SCREEN: ScreenOption = {
  id: "notes.show",
  title: "Notes",
  pluginId: "notes",
  pluginName: "Notes",
  pluginVersion: "1",
};
const VIEWER: ViewerOption = { id: "notes.text", title: "Notes", pluginId: "notes", screen: SCREEN };
const ELEMENTS: readonly ScreenElement[] = [
  { type: "screen", id: "root", children: ["next", "find", "row"] },
  { type: "button", id: "next", label: "Next" },
  { type: "textField", id: "find", label: "Find", value: "" },
  { type: "toolbar", id: "row", children: ["word", "go"] },
  { type: "textField", id: "word", label: "Word", value: "" },
  { type: "button", id: "go", label: "Go" },
];

/** The tab of a viewer whose plugin describes a screen; the test is the plugin and the connection. */
function show({ byName }: { readonly byName?: true } = {}) {
  const store = new WorkspaceStore();
  const { getState: workspace, dispatch, newTabId } = store;
  openViewer(
    { workspace: workspace(), dispatch, newTabId, noteTabMove: () => undefined, layout: "dual" },
    {
      viewerId: VIEWER.id,
      path: { rootId: "media", segments: ["a.txt"] },
      opener: null,
      ...(byName && { byName }),
    },
  );
  const tab = activeTab(workspace());
  const said: ScreenMessage[] = [];
  const session = new ScreenSession(
    (message) => said.push({ ...message, n: said.length + 1 }),
    () => undefined,
  );
  let snapshot: ScreenSnapshot = { phase: { kind: "opening" }, view: undefined, isReached: true };
  let draw: () => void = () => undefined;
  const client = {
    get session() {
      return snapshot.phase.kind === "open" ? session : undefined;
    },
    typing: session,
    snapshot: () => snapshot,
    subscribe: (listener: () => void) => {
      draw = listener;
      return () => undefined;
    },
    start: () => undefined,
    jobsChanged: () => undefined,
    seenChanged: () => undefined,
  } as unknown as ScreenClient;
  const open = new OpenScreens(() => client);
  open.keep([{ tabId: tab.id, screen: SCREEN, isShown: true }]);
  const screens = {
    screenOf: () => SCREEN,
    open,
    input: "fine" as const,
    splits: { shares: {}, onMoved: () => undefined },
    keymap: buildKeymap({ "panel.focusOther": ["Tab"] }),
  };
  const viewers = {
    loaded: true,
    viewerOf: () => VIEWER,
    pageOf: () => undefined,
    run: () => undefined,
    commandOn: () => undefined,
    formats: { size: String, count: String },
    hasTab: () => true,
    onTabs: () => () => undefined,
    keepPlace: () => undefined,
  };
  const onKeyDown = vi.fn();
  const drawing = (of: TabState) => (
    <FrameDeskProvider value={new FrameDesk()}>
      <ScreensProvider value={screens}>
        <ViewersProvider value={viewers}>
          {/* biome-ignore lint/a11y/noStaticElementInteractions: stands for the shell, which hears the keys that a tab leaves. */}
          <div onKeyDown={onKeyDown}>
            <ViewerView tab={of} form="panel" active focusToken={0} />
          </div>
        </ViewersProvider>
      </ScreensProvider>
    </FrameDeskProvider>
  );
  const { rerender } = renderWithApp(drawing(tab));
  const be = (change: Partial<ScreenSnapshot>) =>
    act(() => {
      snapshot = { ...snapshot, ...change };
      draw();
    });
  return {
    said,
    onKeyDown,
    /** The content of the file says that this is its viewer. */
    beSure: () => {
      switchViewer({ workspace: workspace(), dispatch }, tab.id, VIEWER.id);
      rerender(drawing(activeTab(workspace())));
    },
    be,
    phase: (kind: Exclude<ScreenPhase["kind"], "ended">) => be({ phase: { kind } }),
    drawn: () => {
      session.update({ version: 1, answers: 0, whole: true, elements: [...ELEMENTS] });
      be({ phase: { kind: "open" }, view: session.view });
    },
  };
}

const wait = (ms: number) =>
  act(() => {
    vi.advanceTimersByTime(ms);
  });
const text = () => screen.getByRole("region", { name: "a.txt" }).textContent;

describe("a viewer whose plugin describes a screen", () => {
  it("shows the name of the file at once, and says that it opens only when that lasts", () => {
    const { drawn } = show();
    expect(text()).not.toContain("Opening");
    wait(999);
    expect(text()).not.toContain("Opening");
    wait(1);
    expect(text()).toContain("Opening");
    drawn();
    expect(text()).not.toContain("Opening");
    expect(screen.getByRole("button", { name: "Next" })).toBeTruthy();
  });

  it("shows nothing of a file whose content is still asked for", () => {
    const { drawn, beSure } = show({ byName: true });
    drawn();
    expect(screen.queryByRole("button", { name: "Next" })).toBeNull();
    beSure();
    expect(screen.getByRole("button", { name: "Next" })).toBeTruthy();
  });

  it("stays as it was with its buttons off while its plugin starts again, and says so when that lasts", () => {
    const { drawn, phase, said } = show();
    drawn();
    phase("opening");
    const next = screen.getByRole("button", { name: "Next" });
    expect(next.getAttribute("aria-disabled")).toBe("true");
    fireEvent.click(next);
    expect(said).toEqual([]);
    expect(text()).not.toContain("starts again");
    wait(1_000);
    expect(text()).toContain("starts again");
    phase("open");
    expect(text()).not.toContain("starts again");
    fireEvent.click(next);
    expect(said).toMatchObject([{ type: "press", id: "next" }]);
  });

  it("does the same without a connection, and lets a short break pass in silence", () => {
    const { drawn, be, said } = show();
    drawn();
    be({ isReached: false });
    wait(500);
    be({ isReached: true });
    wait(1_000);
    expect(text()).not.toContain("cannot be reached");
    be({ isReached: false });
    wait(1_000);
    expect(text()).toContain("cannot be reached");
    fireEvent.click(screen.getByRole("button", { name: "Next" }));
    expect(said).toEqual([]);
    be({ isReached: true });
    expect(text()).not.toContain("cannot be reached");
  });

  it("leaves Tab to the panels, but not out of a row with a field", () => {
    const { drawn, onKeyDown } = show();
    drawn();
    const leaves = (element: HTMLElement) => {
      onKeyDown.mockClear();
      fireEvent.keyDown(element, { key: "Tab", code: "Tab" });
      return onKeyDown.mock.calls.length > 0;
    };
    expect(leaves(screen.getByRole("button", { name: "Next" }))).toBe(true);
    expect(leaves(screen.getByRole("textbox", { name: "Word" }))).toBe(false);
    expect(leaves(screen.getByRole("button", { name: "Go" }))).toBe(false);
  });
});
