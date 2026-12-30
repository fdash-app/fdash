// @vitest-environment happy-dom
import type { ScreenElement, ScreenMessage } from "@fdash-app/contracts";
import {
  activeTab,
  buildKeymap,
  EARLY_KEY_MS,
  OpenScreens,
  openViewer,
  type ScreenClient,
  type ScreenOption,
  type ScreenPhase,
  ScreenSession,
  type ScreenSnapshot,
  shortcutId,
  switchViewer,
  type TabState,
  type ViewerOption,
} from "@fdash-app/web-core";
import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FrameDesk } from "../features/frames/frame-desk.ts";
import { FrameDeskProvider } from "../features/frames/frame-desk-context.ts";
import { ScreensProvider } from "../features/screens/screens-context.ts";
import { ViewersProvider } from "../features/viewers/viewers-context.ts";
import { WorkspaceStore } from "../features/workspace/workspace-store.ts";
import { fakeChangedTexts } from "../test-support/fake-changed-texts.ts";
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
const NEXT: ScreenElement = { type: "button", id: "next", label: "Next", shortcut: "next" };
const WORD: ScreenElement = { type: "textField", id: "word", label: "Word", value: "" };
const ELEMENTS: readonly ScreenElement[] = [
  { type: "screen", id: "root", children: ["next", "find", "row"] },
  { type: "button", id: "next", label: "Next" },
  { type: "textField", id: "find", label: "Find", value: "", shortcut: "find" },
  { type: "bar", id: "row", children: ["word", "go"] },
  WORD,
  { type: "button", id: "go", label: "Go" },
];

/** The tab of a viewer whose plugin describes a screen; the test is the plugin and the connection. */
function show({
  byName,
  focusToken = 0,
  form = "panel",
}: {
  readonly byName?: true;
  readonly focusToken?: number;
  readonly form?: "panel" | "window";
} = {}) {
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
  const retried: boolean[] = [];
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
    retry: (isAnew: boolean) => retried.push(isAnew),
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
    changed: fakeChangedTexts(),
    input: "fine" as const,
    keymap: buildKeymap({
      ...{ "panel.focusOther": ["Tab"], "entry.view": ["F3"], "tab.close": ["Alt+W"] },
      [shortcutId(SCREEN.id, "find")]: ["Ctrl+F", "F3", "Alt+W"],
      [shortcutId(SCREEN.id, "erase")]: ["Ctrl+E"],
      [shortcutId(SCREEN.id, "next")]: ["Ctrl+M"],
    }),
  };
  const viewers = {
    loaded: true,
    viewerOf: () => VIEWER,
    pageOf: () => undefined,
    run: () => undefined,
    commandOn: () => ({ titleKey: "commands.tab.detach", icon: "detachTab" as const }),
    formats: { size: String, count: String, date: String },
    hasTab: () => true,
    onTabs: () => () => undefined,
    fileLeft: () => ({ byte: 0 }),
    textPlace: () => ({ path: null, byte: 0, keep: () => undefined }),
  };
  const onKeyDown = vi.fn();
  const drawing = (of: TabState) => (
    <FrameDeskProvider value={new FrameDesk()}>
      <ScreensProvider value={screens}>
        <ViewersProvider value={viewers}>
          {/* biome-ignore lint/a11y/noStaticElementInteractions: stands for the shell, which hears the keys that a tab leaves. */}
          <div onKeyDown={onKeyDown}>
            <ViewerView tab={of} form={form} active focusToken={focusToken} />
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
    /** What was drawn before, with a dialog in front. */
    ask: () => {
      const elements = [
        { type: "screen" as const, id: "root", children: ["next", "sure"] },
        { type: "button" as const, id: "next", label: "Next" },
        { type: "dialog" as const, id: "sure", title: "Sure?", children: [] },
      ];
      session.update({ version: 2, answers: said.length, whole: true, elements });
      be({ view: session.view });
    },
    retried,
    look: () => be({ view: session.view }),
    phase: (kind: Exclude<ScreenPhase["kind"], "ended">) => be({ phase: { kind } }),
    drawnWith: (header: string | undefined, elements: readonly ScreenElement[], children: string[] = []) => {
      const root = { type: "screen" as const, id: "root", children, ...(header && { header }) };
      session.update({
        version: said.length + 1,
        answers: said.length,
        whole: true,
        elements: [root, ...elements],
      });
      be({ phase: { kind: "open" }, view: session.view });
    },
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
  it("has the header that its plugin arranges in the place of its own, before the buttons of fdash", () => {
    const { drawnWith, said } = show();
    const region = () => within(screen.getByRole("region", { name: "a.txt" }));
    expect(region().getByRole("heading", { name: "a.txt" })).toBeTruthy();
    drawnWith("tools", [
      { type: "bar", id: "tools", children: ["name", "gap", "menu"] },
      { type: "text", id: "name", text: "Letter", style: "title" },
      { type: "spacer", id: "gap" },
      { type: "menu", id: "menu", children: ["find"] },
      { type: "button", id: "find", label: "Find", icon: "search", error: "No room" },
    ]);
    expect(
      region()
        .getAllByRole("heading")
        .map(({ textContent }) => textContent),
    ).toEqual(["Letter"]);
    const buttons = region()
      .getAllByRole("button")
      .map((one) => one.getAttribute("aria-label") ?? one.textContent);
    expect(buttons.slice(0, 2)).toEqual(["Find", "Move to a new window"]);
    // The header has one line, so what is wrong stands in the screen.
    expect(region().getByRole("alert").textContent).toContain("No room");
    fireEvent.click(region().getByRole("button", { name: "Find" }));
    expect(said).toMatchObject([{ type: "press", id: "find" }]);
  });

  it("has no header when its plugin writes none, or an empty one, but fdash's until it is drawn", () => {
    const { drawnWith } = show();
    const region = () => within(screen.getByRole("region", { name: "a.txt" }));
    expect(region().getByRole("heading", { name: "a.txt" })).toBeTruthy();
    const next: ScreenElement = { type: "button", id: "next", label: "Next" };
    drawnWith(undefined, [next]);
    expect(region().queryByRole("banner")).toBeNull();
    expect(region().queryByRole("heading")).toBeNull();
    const title: ScreenElement = { type: "text", id: "name", text: "Letter", style: "title" };
    drawnWith("tools", [{ type: "bar", id: "tools", children: ["name"] }, title]);
    expect(region().getByRole("heading").textContent).toBe("Letter");
    drawnWith("tools", [{ type: "bar", id: "tools", children: [] }]);
    expect(region().queryByRole("banner")).toBeNull();
  });

  it("keeps its strip with the name and fdash's buttons in a window of its own, whatever its plugin writes", () => {
    const { drawnWith } = show({ form: "window" });
    const names = () => screen.getAllByRole("button").map((button) => button.getAttribute("aria-label"));
    const strip = () => within(screen.getByRole("banner"));
    const attach = names();
    expect(attach).toHaveLength(1);
    drawnWith(undefined, []);
    expect(strip().getByRole("heading", { name: "a.txt" })).toBeTruthy();
    expect(names()).toEqual(attach);
    drawnWith("tools", [
      { type: "bar", id: "tools", children: ["word", "go"] },
      { type: "textField", id: "word", label: "Word", value: "" },
      { type: "button", id: "go", label: "Go" },
    ]);
    expect(strip().queryByRole("heading")).toBeNull();
    expect(names()).toEqual([null, ...attach]);
  });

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

  it("has the focus where nothing can be pressed until it is drawn, as a held Enter goes on, then on its first control", () => {
    const { drawn } = show({ focusToken: 1 });
    const place = screen.getByRole("group", { name: "a.txt" });
    expect(screen.getAllByRole("button").length).toBeGreaterThan(0);
    expect(place.ownerDocument.activeElement).toBe(place);
    drawn();
    expect(place.ownerDocument.activeElement).toBe(screen.getByRole("button", { name: "Next" }));
  });

  describe("a shortcut pressed before the screen is drawn", () => {
    const press = (key: string, more = {}) =>
      fireEvent.keyDown(screen.getByRole("group", { name: "a.txt" }), {
        ...{ key, code: `Key${key.toUpperCase()}`, ctrlKey: true },
        ...more,
      });

    it("is done once it is, and fdash and the browser do not get it", () => {
      const { drawn, look, onKeyDown } = show({ focusToken: 1 });
      expect(press("f")).toBe(false);
      expect(onKeyDown).not.toHaveBeenCalled();
      drawn();
      look();
      expect(screen.getByRole("textbox", { name: "Find" }).matches(":focus")).toBe(true);
    });

    it("is not one that is held since before, nor a key of fdash", () => {
      const { drawn, onKeyDown } = show({ focusToken: 1 });
      press("f", { repeat: true });
      expect(press("k")).toBe(true);
      expect(onKeyDown).toHaveBeenCalledOnce();
      drawn();
      expect(screen.getByRole("button", { name: "Next" }).matches(":focus")).toBe(true);
    });

    it("is forgotten when the user went elsewhere meanwhile", () => {
      const { drawn } = show({ focusToken: 1 });
      press("f");
      const other = screen.getByRole("button", { name: "Move to a new window" });
      other.focus();
      drawn();
      expect(screen.getByRole("textbox", { name: "Find" }).matches(":focus")).toBe(false);
    });

    it("goes before the one that was pressed first", () => {
      const { drawnWith, said } = show({ focusToken: 1 });
      press("f");
      press("m");
      drawnWith(undefined, [NEXT], ["next"]);
      expect(said).toMatchObject([{ type: "press", id: "next" }]);
    });

    it.each([
      ["another key", () => press("ArrowDown", { ctrlKey: false })],
      ["a press with the pointer", () => fireEvent.pointerDown(screen.getByRole("group", { name: "a.txt" }))],
      ["a while", () => vi.advanceTimersByTime(EARLY_KEY_MS)],
      [
        "a look at another tab of the browser",
        () => {
          const { ownerDocument } = screen.getByRole("group", { name: "a.txt" });
          vi.spyOn(ownerDocument, "visibilityState", "get").mockReturnValue("hidden");
          fireEvent(ownerDocument, new Event("visibilitychange"));
        },
      ],
    ])("is forgotten after %s", (_, happens) => {
      const { drawn } = show({ focusToken: 1 });
      press("f");
      happens();
      drawn();
      expect(screen.getByRole("textbox", { name: "Find" }).matches(":focus")).toBe(false);
    });

    it("presses nothing dangerous", () => {
      const { drawnWith, said } = show({ focusToken: 1 });
      press("e");
      drawnWith(
        undefined,
        [{ type: "button", id: "erase", label: "Erase", shortcut: "erase", style: "danger" }],
        ["erase"],
      );
      expect(said).toEqual([]);
      press("e");
      expect(said).toMatchObject([{ type: "press", id: "erase" }]);
    });

    it("is none of the keys that leave a screen which does not come", () => {
      const { onKeyDown } = show({ focusToken: 1 });
      press("Escape", { ctrlKey: false });
      press("F3", { code: "F3", ctrlKey: false });
      press("w", { ctrlKey: false, altKey: true });
      expect(onKeyDown).toHaveBeenCalledTimes(3);
    });

    it("is forgotten when the screen could not open", () => {
      const { drawn, be } = show({ focusToken: 1 });
      press("f");
      be({ phase: { kind: "ended", error: undefined, mayBeginAnew: false } });
      be({ phase: { kind: "opening" } });
      drawn();
      expect(screen.getByRole("textbox", { name: "Find" }).matches(":focus")).toBe(false);
    });
  });

  it("shows nothing of a file whose content is still asked for", () => {
    const { drawn, beSure } = show({ byName: true });
    drawn();
    expect(screen.queryByRole("button", { name: "Next" })).toBeNull();
    beSure();
    expect(screen.getByRole("button", { name: "Next" })).toBeTruthy();
  });

  it("keeps its drawing beside the reason and Retry when its plugin does not come back", () => {
    const { drawn, be, retried } = show();
    drawn();
    be({
      phase: { kind: "ended", error: { code: "PLUGIN_ERROR", message: "It crashed" }, mayBeginAnew: true },
    });
    expect(screen.getByRole("alert").textContent).toContain("It crashed");
    const word = screen.getByRole("textbox", { name: "Word" });
    fireEvent.change(word, { target: { value: "still typed" } });
    expect(screen.getByRole("button", { name: "Next" }).getAttribute("aria-disabled")).toBe("true");
    fireEvent.click(screen.getByRole("button", { name: "Retry" }));
    fireEvent.click(screen.getByRole("button", { name: "Begin anew" }));
    expect(retried).toEqual([false, true]);
    const group = screen.getByRole("group", { name: "a.txt" });
    expect(group.ownerDocument.activeElement).toBe(group);
  });

  it("says it in its dialog too, which covers the rest", () => {
    const { drawn, ask, be, retried } = show();
    drawn();
    ask();
    be({ phase: { kind: "ended", error: undefined, mayBeginAnew: false } });
    const dialog = within(screen.getByRole("dialog", { name: "Sure?" }));
    fireEvent.click(dialog.getByRole("button", { name: "Retry" }));
    expect(retried).toEqual([false]);
  });

  it("closes a dialog by itself while its plugin is away, and goes on with the fields", () => {
    const { drawn, ask, phase, look, said } = show();
    drawn();
    ask();
    phase("opening");
    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    look();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(said).toEqual([]);
  });

  it("says only why it does not open when it was never drawn", () => {
    const { be } = show();
    be({
      phase: { kind: "ended", error: { code: "PLUGIN_ERROR", message: "No data" }, mayBeginAnew: false },
    });
    expect(screen.getByRole("alert").textContent).toContain("No data");
    expect(screen.queryByRole("button", { name: "Next" })).toBeNull();
    expect(screen.getByRole("button", { name: "Retry" })).toBeTruthy();
  });

  it("stays as it was with its buttons at rest while its plugin starts again, and says so when that lasts", () => {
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

  it("does not leave a header with a field at Tab either", () => {
    const { drawnWith, onKeyDown } = show();
    const leaves = (element: HTMLElement) => {
      onKeyDown.mockClear();
      fireEvent.keyDown(element, { key: "Tab", code: "Tab" });
      return onKeyDown.mock.calls.length > 0;
    };
    const go: ScreenElement = { type: "button", id: "go", label: "Go" };
    drawnWith("top", [{ type: "bar", id: "top", children: ["word", "go"] }, WORD, go]);
    expect(leaves(screen.getByRole("textbox", { name: "Word" }))).toBe(false);
    expect(leaves(screen.getByRole("button", { name: "Go" }))).toBe(false);
    drawnWith("top", [{ type: "bar", id: "top", children: ["go"] }, go]);
    expect(leaves(screen.getByRole("button", { name: "Go" }))).toBe(true);
  });
});
