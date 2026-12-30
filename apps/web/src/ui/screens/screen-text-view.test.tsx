// @vitest-environment happy-dom
import type {
  ScreenElement,
  ScreenElementOf,
  ScreenMessage,
  ScreenTextNews,
  TextEncodingDto,
  TextEncodingViewDto,
  TextSpanDto,
} from "@fdash-app/contracts";
import {
  buildKeymap,
  OpenScreens,
  type ScreenClient,
  type ScreenOption,
  ScreenSession,
  type ScreenView,
} from "@fdash-app/web-core";
import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { useSyncExternalStore } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ScreensProvider } from "../../features/screens/screens-context.ts";
import { useTextAhead } from "../../features/screens/use-text-ahead.ts";
import { ViewersProvider, type ViewersView } from "../../features/viewers/viewers-context.ts";
import { fakeChangedTexts } from "../../test-support/fake-changed-texts.ts";
import { EMPTY_VIEW, FakeTextLogic } from "../../test-support/fake-text-logic.ts";
import { renderWithApp } from "../../test-support/render.tsx";
import { loadPart } from "../text-viewer/load-text-part.ts";
import { ScreenDrawing } from "./screen-drawing.tsx";

/** Closes the tab, whose texts would be kept for the next test. */
let closeTab: () => void = () => undefined;
afterEach(() => {
  cleanup();
  closeTab();
  vi.restoreAllMocks();
});

const SCREEN = { id: "log", pluginId: "logs", pluginName: "Logs", pluginVersion: "1" } as ScreenOption;
const PATH = { rootId: "media", segments: ["a.log"] };
const NEWS: ScreenTextNews = {
  place: 4,
  size: 9,
  encoding: "utf-8",
  isSmall: true,
};
const LOG: ScreenElementOf<"textView"> = {
  type: "textView",
  id: "log",
  label: "Log",
  view: 1,
  source: { from: "file", path: PATH },
};

function Drawn(props: {
  readonly client: ScreenClient;
  readonly subscribe: (draw: () => void) => () => void;
  readonly view: () => ScreenView;
}) {
  const view = useSyncExternalStore(props.subscribe, props.view);
  return (
    <ScreenDrawing
      tabId="1"
      screen={SCREEN}
      client={props.client}
      view={view}
      isActive
      isAway={props.client.session === undefined}
      words={null}
      width={60}
    />
  );
}

/** The app opens the file by itself, as for a viewer that `reads: "text"`; its path is another object than that of the plugin. */
function Ahead() {
  const path = { segments: ["a.log"], rootId: "media" };
  useTextAhead({ load: loadPart, tabId: "1", pluginId: "logs", path });
  return null;
}

function show(first: ScreenElementOf<"textView"> = LOG, isAhead = false) {
  const logics = FakeTextLogic.install();
  const said: ScreenMessage[] = [];
  const drawn = new Set<() => void>();
  const newSession = () =>
    new ScreenSession(
      (message) => said.push({ ...message, n: said.length + 1 }),
      () => {
        for (const draw of drawn) draw();
      },
    );
  let session = newSession();
  let isHeard = true;
  const client = {
    get session() {
      return isHeard ? session : undefined;
    },
    get typing() {
      return session;
    },
    notDrawn: vi.fn(),
  } as unknown as ScreenClient;
  let version = 0;
  const update = (element: ScreenElementOf<"textView">, others: readonly (typeof element)[] = []) => {
    version += 1;
    const line: ScreenElement = { type: "line", id: "line", children: ["place"] };
    const place: ScreenElement = { type: "textPlace", id: "place", view: element.view };
    const next: ScreenElement = {
      type: "button",
      id: "next",
      label: "Next",
      act: { view: element.view, do: "findNext" },
    };
    const find: ScreenElement = {
      type: "textField",
      id: "find",
      label: "Find",
      value: "",
      act: { view: element.view, do: "findPrevious" },
      repeats: true,
    };
    const children = [element.id, line.id, next.id, find.id, ...others.map(({ id }) => id)];
    const root: ScreenElement = { type: "screen", id: "root", children };
    const whole = version === 1 ? ({ whole: true } as const) : {};
    session.update({
      version,
      answers: said.length,
      ...whole,
      elements: [root, element, line, place, next, find, ...others],
    });
  };
  update(first);
  const gone = new Set<() => void>();
  let isOpen = true;
  const kept: unknown[] = [];
  /** What the tab keeps by element and file, 7 where nothing was kept since the page was loaded. */
  const places = new Map<string, { byte?: number; encoding?: TextEncodingDto | null }>();
  const viewers: ViewersView = {
    loaded: true,
    viewerOf: () => undefined,
    pageOf: () => undefined,
    run: () => undefined,
    commandOn: () => undefined,
    formats: { size: String, count: String, date: String },
    hasTab: () => isOpen,
    onTabs: (listener) => {
      gone.add(listener);
      return () => gone.delete(listener);
    },
    fileLeft: () => ({ byte: 7 }),
    textPlace: (_, element, path) => {
      const at = JSON.stringify([element, path]);
      return {
        byte: 7,
        ...places.get(at),
        path,
        keep: (left) => {
          places.set(at, { ...places.get(at), ...left });
          kept.push({ element, file: path?.segments.at(-1), ...left });
        },
      };
    },
  };
  closeTab = () => {
    isOpen = false;
    for (const listener of gone) listener();
  };
  const context = {
    screenOf: () => SCREEN,
    changed: fakeChangedTexts(),
    open: new OpenScreens(() => client),
    input: "fine",
    keymap: buildKeymap({}),
  } as const;
  const subscribe = (draw: () => void) => {
    drawn.add(draw);
    return () => drawn.delete(draw);
  };
  renderWithApp(
    <ViewersProvider value={viewers}>
      <ScreensProvider value={context}>
        {isAhead ? <Ahead /> : null}
        <Drawn client={client} subscribe={subscribe} view={() => session.view} />
      </ScreensProvider>
    </ViewersProvider>,
  );
  const logic = async () => {
    await waitFor(() => expect(text().textContent).toBe("one\ntwo"));
    const last = logics.at(-1);
    if (last === undefined) throw new Error("No logic was started");
    return last;
  };
  const lose = () =>
    act(() => {
      isHeard = false;
      for (const draw of drawn) draw();
    });
  return {
    kept,
    places,
    said,
    session,
    logics,
    logic,
    lose,
    update: (element: typeof LOG, then: () => unknown = () => undefined, others?: readonly (typeof LOG)[]) =>
      act(() => {
        update(element, others);
        then();
      }),
    /** The plugin ended, and its screen was opened again. */
    reopen: (element: typeof LOG) =>
      act(() => {
        session = newSession();
        version = 0;
        update(element);
      }),
  };
}

const text = (): HTMLElement => screen.getByRole("document", { name: "Log" });

describe("the text of a described screen", () => {
  it("opens where it was left, with what the plugin says of it, and without panels", async () => {
    const { logic } = show({
      ...LOG,
      wrap: true,
      breakLinesAfter: 4096,
      follow: true,
      search: { text: "two" },
    });
    expect((await logic()).told.slice(0, 3)).toEqual([
      {
        tell: "open",
        path: "/media/a.log",
        byte: 7,
        options: { wordWrap: true, lineNumbers: false, breakLinesAfter: 4096 },
        encoding: null,
      },
      { tell: "search", text: "two", matchCase: false },
      { tell: "follow", isOn: true },
    ]);
  });

  it("takes up the text that the app opened ahead of the plugin, and has it as the plugin wants", async () => {
    const { logic, logics } = show({ ...LOG, lineNumbers: true }, true);
    await logic();
    // Both asked before a logic was there; only one of them opened the file.
    const [told = [], ...others] = logics.map((each) => each.told).filter((told) => told.length > 0);
    expect(others).toEqual([]);
    expect(told.map((one) => one.tell).slice(0, 2)).toEqual(["open", "options"]);
    expect(told[0]).toMatchObject({ byte: 7 });
    expect(told).toContainEqual({ tell: "options", options: { wordWrap: false, lineNumbers: true } });
  });

  it("tells the text what changed before it does what the plugin wants", async () => {
    const { logic, session, update } = show();
    const { told } = await logic();
    told.length = 0;
    update({ ...LOG, lineNumbers: true, search: { text: "two", matchCase: true } });
    await act(() => session.texts.act(1, { do: "findNext" }));
    expect(told.filter(({ tell }) => tell !== "seen")).toEqual([
      { tell: "options", options: { wordWrap: false, lineNumbers: true } },
      { tell: "search", text: "two", matchCase: true },
      { tell: "follow", isOn: false },
      { tell: "act", act: { do: "findNext" } },
    ]);
  });

  it("does what came with a change only once the text knows of that, though it is not drawn yet", async () => {
    const { logic, session, update } = show();
    const { told } = await logic();
    told.length = 0;
    update({ ...LOG, search: { text: "two" } }, () => session.texts.act(1, { do: "findNext" }));
    const kinds = told.filter(({ tell }) => tell === "search" || tell === "act");
    expect(kinds.slice(0, 2)).toEqual([
      { tell: "search", text: "two", matchCase: false },
      { tell: "act", act: { do: "findNext" } },
    ]);
  });

  it("does what a button or Enter carries by itself, also while the plugin is away", async () => {
    const { logic, said, lose } = show();
    const { told } = await logic();
    const acts = () => told.flatMap((one) => (one.tell === "act" ? [one.act.do] : []));
    fireEvent.click(screen.getByRole("button", { name: "Next" }));
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Find" }), { key: "Enter" });
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Find" }), { key: "Enter", repeat: true });
    expect(acts()).toEqual(["findNext", "findPrevious", "findPrevious"]);
    expect(said).toEqual([]);
    lose();
    // It needs no plugin, so it does not rest.
    expect(screen.getByRole("button", { name: "Next" }).getAttribute("aria-disabled")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Next" }));
    expect(acts()).toHaveLength(4);
    // The plugin has not heard of this text, so the search would be for another one.
    fireEvent.change(screen.getByRole("textbox", { name: "Find" }), { target: { value: "x" } });
    fireEvent.click(screen.getByRole("button", { name: "Next" }));
    expect(acts()).toHaveLength(4);
  });

  it("scrolls and goes to an end by the keys that a button leaves over", async () => {
    const { logic } = show();
    const shown = await logic();
    const keys = vi.spyOn(shown, "key");
    const next = screen.getByRole("button", { name: "Next" });
    for (const key of ["End", "Enter", " ", "PageDown"])
      fireEvent.keyDown(next, { key, code: key === " " ? "Space" : key });
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Find" }), { key: "End", code: "End" });
    expect(keys.mock.calls.map(([chord]) => chord)).toEqual(["End", "PageDown"]);
  });

  it("scrolls by itself for a button, and sideways, where the browser would scroll what is around the text", async () => {
    const { logic } = show();
    const shown = await logic();
    vi.spyOn(shown, "key").mockReturnValue("scroll");
    const scrolled = vi.spyOn(text(), "scrollBy");
    const isLeftToBrowser = (on: HTMLElement, key: string) => fireEvent.keyDown(on, { key, code: key });
    const next = screen.getByRole("button", { name: "Next" });
    expect(["ArrowDown", "ArrowRight"].map((key) => isLeftToBrowser(next, key))).toEqual([false, false]);
    expect(["ArrowDown", "ArrowRight"].map((key) => isLeftToBrowser(text(), key))).toEqual([true, false]);
    expect(scrolled).toHaveBeenCalledTimes(3);
  });

  it("does what the plugin wanted before the text was there, and tells it how the view is", async () => {
    const { logic, session, said } = show();
    const answer = session.texts.act(1, { do: "goTo", byte: 4 });
    const text = await logic();
    expect(await answer).toEqual({ result: null });
    expect(text.told).toContainEqual({ tell: "act", act: { do: "goTo", byte: 4 } });
    text.view = { ...EMPTY_VIEW, news: NEWS };
    await act(() => session.texts.act(1, { do: "goToEnd" }));
    expect(said).toContainEqual({ type: "textView", n: 1, view: 1, news: NEWS });
  });

  it("says beside the text where the user is in it, without the plugin", async () => {
    const { logic, session, said } = show();
    const text = await logic();
    expect(screen.getByTestId("text-place").textContent).toBe("");
    const place = [
      { key: "position", values: { percent: { is: "count", count: 40 }, size: { is: "size", bytes: 9 } } },
      { key: "line", values: { line: { is: "count", count: 7 } } },
    ] as const;
    text.view = { ...EMPTY_VIEW, frame: { ...EMPTY_VIEW.frame, place: [...place] } };
    await act(() => session.texts.act(1, { do: "goToEnd" }));
    expect(screen.getByTestId("text-place").textContent).toBe("40 %, 9 · Line 7");
    expect(said).toEqual([]);
  });

  it("says why nothing more of the text is read, and tells the plugin", async () => {
    const { logic, session, said } = show();
    const shown = await logic();
    const note = { said: { key: "readFailed", values: {} }, isFailure: true } as const;
    shown.view = { ...EMPTY_VIEW, frame: { ...EMPTY_VIEW.frame, note } };
    await act(() => session.texts.act(1, { do: "goToEnd" }));
    const status = screen.getAllByRole("status").find((element) => element.textContent !== "");
    const problem = status?.textContent;
    expect(problem).toBeTruthy();
    expect(said).toContainEqual({ type: "textView", n: 1, view: 1, problem });
    fireEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(shown.told).toContainEqual({ tell: "retry" });
    expect(text().ownerDocument.activeElement).toBe(text());
  });

  it("says after a moment that a text is still loading, until something of it is there", async () => {
    const { logic, session } = show();
    const shown = await logic();
    expect(text().getAttribute("aria-busy")).toBe("true");
    const said = () => screen.queryAllByRole("status").map((status) => status.textContent);
    expect(said()).toEqual([""]);
    await waitFor(() => expect(said()).toEqual(["Loading…"]));
    shown.view = { ...EMPTY_VIEW, news: NEWS };
    await act(() => session.texts.act(1, { do: "goToEnd" }));
    expect(said()).toEqual([]);
    expect(text().getAttribute("aria-busy")).toBe("false");
  });

  const CHOICES: TextEncodingViewDto["choices"] = [
    { encoding: "utf-8", name: "UTF-8" },
    { encoding: "windows-1250", name: "Windows-1250" },
  ];
  const inDoubt = (chosen: TextEncodingDto | null) => ({
    ...EMPTY_VIEW,
    frame: {
      ...EMPTY_VIEW.frame,
      note: { said: { key: "binary", values: {} }, isFailure: false } as const,
      encoding: { encoding: "windows-1250" as const, chosen, choices: CHOICES },
    },
  });

  it("lets the user choose the encoding where there is a doubt, and keeps the choice", async () => {
    const { logic, logics, session, kept, reopen } = show();
    const shown = await logic();
    expect(screen.queryByRole("combobox")).toBeNull();
    shown.view = inDoubt(null);
    await act(() => session.texts.act(1, { do: "goToEnd" }));
    expect(screen.getAllByRole("status").some((note) => note.textContent.includes("binary file"))).toBe(true);
    const choice = () => screen.getByRole<HTMLSelectElement>("combobox", { name: "Encoding" });
    expect(choice().selectedOptions[0]?.textContent).toBe("Automatic (Windows-1250)");
    shown.view = inDoubt("windows-1250");
    fireEvent.change(choice(), { target: { value: "windows-1250" } });
    expect(shown.told).toContainEqual({ tell: "encoding", encoding: "windows-1250" });
    expect(kept.at(-1)).toEqual({ element: "log", file: "a.log", encoding: "windows-1250" });
    expect([...choice().options].map((option) => option.textContent)).toEqual([
      "Automatic",
      "UTF-8",
      "Windows-1250",
    ]);
    // The screen is opened again: the text begins as the user chose.
    reopen({ ...LOG, view: 2 });
    await waitFor(() => expect(logics).toHaveLength(2));
    expect(logics[1]?.told[0]).toMatchObject({ tell: "open", encoding: "windows-1250" });
  });

  it("takes the encoding of the plugin until the user chooses, also that the bytes tell it", async () => {
    const source = { from: "file", path: PATH, encoding: "iso-8859-2" } as const;
    const { logic, logics, session, reopen } = show({ ...LOG, source });
    const shown = await logic();
    expect(shown.told[0]).toMatchObject({ encoding: "iso-8859-2" });
    shown.view = inDoubt("iso-8859-2");
    await act(() => session.texts.act(1, { do: "goToEnd" }));
    fireEvent.change(screen.getByRole("combobox"), { target: { value: "" } });
    expect(shown.told).toContainEqual({ tell: "encoding", encoding: null });
    reopen({ ...LOG, view: 2, source });
    await waitFor(() => expect(logics).toHaveLength(2));
    expect(logics[1]?.told[0]).toMatchObject({ tell: "open", encoding: null });
  });

  it("leaves the choice to a screen that offers it, and keeps it for the page that is loaded again", async () => {
    const { logic, session, kept, update } = show({ ...LOG, encoding: "automatic" });
    const shown = await logic();
    expect(shown.told[0]).toMatchObject({ tell: "open", encoding: null });
    shown.view = inDoubt(null);
    await act(() => session.texts.act(1, { do: "goToEnd" }));
    // Its row is not there, but what is wrong is said.
    expect(screen.queryByRole("combobox")).toBeNull();
    expect(screen.getAllByRole("status").some((note) => note.textContent.includes("binary file"))).toBe(true);
    update({ ...LOG, encoding: "windows-1250" });
    expect(shown.told).toContainEqual({ tell: "encoding", encoding: "windows-1250" });
    expect(kept).toContainEqual({ element: "log", file: "a.log", encoding: "windows-1250" });
  });

  it("does not read a text of the plugin's own in the encoding that was chosen for the file there", async () => {
    const { logic, logics, places, reopen } = show();
    await logic();
    // A tab keeps such a text beside the file that it shows.
    places.set(JSON.stringify(["log", null]), { encoding: "windows-1250" });
    reopen({ ...LOG, view: 2, source: { from: "own", text: "á" } });
    await waitFor(() => expect(logics).toHaveLength(2));
    expect(logics[1]?.told[0]).toMatchObject({ tell: "open", path: null, encoding: null });
  });

  it("says and does nothing of the file before for the next one", async () => {
    const { logic, logics, session, said, update } = show();
    const old = await logic();
    const place = [{ key: "line", values: { line: { is: "count", count: 7 } } }] as const;
    const note = { said: { key: "readFailed", values: {} }, isFailure: true } as const;
    old.view = { ...EMPTY_VIEW, news: NEWS, frame: { ...EMPTY_VIEW.frame, place: [...place], note } };
    await act(() => session.texts.act(1, { do: "goToEnd" }));
    expect(screen.getByTestId("text-place").textContent).toBe("Line 7");
    text().focus();
    const line = session.texts.act(1, { do: "goToLine", line: 5 });
    const acts = () => old.told.filter(({ tell }) => tell === "act").length;
    const before = acts();
    // The plugin does something with the new text in the same update.
    const next: typeof LOG = {
      ...LOG,
      view: 2,
      source: { from: "file", path: { rootId: "media", segments: ["b.log"] } },
    };
    update(next, () => void session.texts.act(2, { do: "findNext" }));
    expect(text().textContent).toBe("");
    expect(screen.queryByTestId("text-place")).toBeNull();
    expect(await line).toMatchObject({ error: { code: "CANCELLED" } });
    await logic();
    expect(acts()).toBe(before);
    expect(logics).toHaveLength(2);
    expect(logics[1]?.told).toContainEqual({ tell: "act", act: { do: "findNext" } });
    expect(said.filter((message) => message.type === "textView" && message.view === 2)).toEqual([]);
    expect(text().ownerDocument.activeElement).toBe(text());
  });

  it("keeps the place of the file before with that file, also as its text goes out of sight", async () => {
    const { logic, kept, update } = show();
    const old = await logic();
    // The user scrolled a moment ago, so only leaving it says where the text is.
    old.tell = (told) => {
      if (told.tell === "left") old.view = { ...EMPTY_VIEW, byte: 50 };
    };
    const path = { rootId: "media", segments: ["b.log"] };
    update({ ...LOG, view: 2, source: { from: "file", path } });
    expect(text().getAttribute("aria-busy")).toBe("true");
    expect(kept).toEqual([{ element: "log", file: "a.log", byte: 50 }]);
    await logic();
    expect(kept).toHaveLength(1);
  });

  describe("of the plugin's own", () => {
    const own = (view: number, text: string): typeof LOG => ({ ...LOG, view, source: { from: "own", text } });
    const openedAt = (logic: FakeTextLogic | undefined) =>
      logic?.told.flatMap((told) => (told.tell === "open" ? [told.byte] : []));

    it("goes on where it was left once, and the next one at that element begins at its beginning", async () => {
      const { logic, logics, session, kept, update } = show(own(1, "first"));
      const first = await logic();
      expect(openedAt(first)).toEqual([7]);
      first.view = { ...EMPTY_VIEW, byte: 5000 };
      await act(() => session.texts.act(1, { do: "goToEnd" }));
      expect(kept).toEqual([{ element: "log", byte: 5000 }]);
      update(own(2, "second"));
      await waitFor(() => expect(logics).toHaveLength(2));
      expect(openedAt(logics[1])).toEqual([0]);
      // Or a reload would open it at the place of the first.
      expect(kept.at(-1)).toEqual({ element: "log", byte: 0 });
    });

    it("begins so too when the one before was not even open yet", async () => {
      const { logic, logics, update } = show(own(1, "first"));
      update(own(2, "second"));
      await logic();
      expect(logics.map(openedAt)).toEqual([[0]]);
    });

    it("goes on where it was left when the plugin was started again, whatever its view is called then", async () => {
      const { logic, logics, session, update, reopen } = show(own(1, "first"));
      await logic();
      update(own(2, "second"));
      await waitFor(() => expect(logics).toHaveLength(2));
      if (logics[1] !== undefined) logics[1].view = { ...EMPTY_VIEW, byte: 80 };
      await act(() => session.texts.act(2, { do: "goToEnd" }));
      reopen(own(1, "second"));
      await waitFor(() => expect(logics).toHaveLength(3));
      expect(openedAt(logics[2])).toEqual([80]);
    });
  });

  it("takes its place along to another element", async () => {
    const { logic, logics, kept, update } = show();
    const other: typeof LOG = { ...LOG, id: "other", label: "Other", view: 2 };
    (await logic()).view = { ...EMPTY_VIEW, byte: 10 };
    update(LOG, () => undefined, [other]);
    await waitFor(() => expect(logics).toHaveLength(2));
    if (logics[1] !== undefined) logics[1].view = { ...EMPTY_VIEW, byte: 20 };
    const placeOf = (element: string) =>
      (kept as readonly { readonly element: string; readonly byte: number }[]).findLast(
        (one) => one.element === element,
      )?.byte;
    update({ ...LOG, view: 2 }, () => undefined, [{ ...other, view: 1 }]);
    await waitFor(() => expect([placeOf("log"), placeOf("other")]).toEqual([20, 10]));
    expect(logics).toHaveLength(2);
  });

  it("answers why a line was not reached: somebody went elsewhere, or it cannot be read", async () => {
    const { logic, session } = show();
    const shown = await logic();
    const goThere = () => act(async () => session.texts.act(1, { do: "goToLine", line: 5 }));
    shown.view = { ...EMPTY_VIEW, arrival: { came: "nowhere" } };
    expect(await goThere()).toMatchObject({ error: { code: "CANCELLED" } });
    const note = { said: { key: "readFailed", values: {} }, isFailure: true } as const;
    shown.view = { ...EMPTY_VIEW, arrival: { came: "nowhere" }, frame: { ...EMPTY_VIEW.frame, note } };
    const failed = await goThere();
    expect(failed).toMatchObject({ error: { code: "IO_ERROR" } });
    const status = screen.getAllByRole("status").find((element) => element.textContent !== "");
    expect(failed).toMatchObject({ error: { message: status?.textContent } });
  });

  it("says that the logic failed, and Retry begins with a new one", async () => {
    vi.stubGlobal("reportError", vi.fn());
    const { logic, logics, session } = show();
    (await logic()).isBroken = true;
    await act(() => session.texts.act(1, { do: "goToEnd" }));
    fireEvent.click(await screen.findByRole("button", { name: "Retry" }));
    await logic();
    expect(logics).toHaveLength(2);
  });

  it("rests in a window that nobody sees, and goes on when it is seen again", async () => {
    const { logic } = show();
    const shown = await logic();
    const { ownerDocument } = text();
    const visibility = vi.spyOn(ownerDocument, "visibilityState", "get").mockReturnValue("hidden");
    act(() => void ownerDocument.dispatchEvent(new Event("visibilitychange")));
    expect(shown.told.at(-1)).toEqual({ tell: "left" });
    visibility.mockReturnValue("visible");
    shown.view = { ...shown.view, blocks: [] };
    act(() => void ownerDocument.dispatchEvent(new Event("visibilitychange")));
    expect(text().textContent).toBe("");
  });

  it("tells the logic what the user selects in the document, and nothing twice", async () => {
    const { logic } = show();
    const shown = await logic();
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
    const selected = shown.told.filter(({ tell }) => tell === "selected");
    expect(selected).toEqual([{ tell: "selected", span }]);
  });

  it("ends the logic with its tab", async () => {
    const { logic } = show();
    const shown = await logic();
    closeTab();
    const count = shown.told.length;
    fireEvent.keyDown(text(), { key: "End", code: "End" });
    expect(shown.told).toHaveLength(count);
  });
});
