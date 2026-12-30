// @vitest-environment happy-dom
import type { ScreenElement, ScreenRow, ScreenUpdate } from "@fdash-app/contracts";
import {
  activeTab,
  buildKeymap,
  OpenScreens,
  openViewer,
  type ScreenOption,
  switchViewer,
} from "@fdash-app/web-core";
import { crash, ScreenBench } from "@fdash-app/web-core/testing";
import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { DropStateContext, DropZones } from "../features/drag/drop-zones.ts";
import { FrameDesk } from "../features/frames/frame-desk.ts";
import { FrameDeskProvider } from "../features/frames/frame-desk-context.ts";
import { ScreensProvider } from "../features/screens/screens-context.ts";
import { ViewersProvider, type ViewersView } from "../features/viewers/viewers-context.ts";
import { WorkspaceStore } from "../features/workspace/workspace-store.ts";
import { fakeChangedTexts } from "../test-support/fake-changed-texts.ts";
import { renderWithApp } from "../test-support/render.tsx";
import { ScreenTab } from "./screen-view.tsx";

/** What a described screen does while its plugin is away, and how it comes back, with the real client of the screen. */

beforeEach(() => {
  vi.useFakeTimers();
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(800);
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(300);
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const SCREEN = { id: "notes", pluginId: "notes", pluginName: "Notes", pluginVersion: "1" } as ScreenOption;

const remove = (what: string): ScreenElement => ({
  ...{ type: "button", id: "0", label: `Delete ${what}`, confirm: `Delete ${what} for ever?` },
});
const root = (...children: string[]): ScreenElement => ({ type: "screen", id: "root", children });

/** The tab of a screen; the test is the plugin and the core. */
async function show(...elements: ScreenElement[]) {
  const bench = new ScreenBench();
  const store = new WorkspaceStore();
  const { getState: workspace, dispatch, newTabId } = store;
  openViewer(
    { workspace: workspace(), dispatch, newTabId, noteTabMove: () => undefined, layout: "dual" },
    { viewerId: "notes", path: { rootId: "media", segments: ["a.txt"] }, opener: null },
  );
  const tab = activeTab(workspace());
  switchViewer({ workspace: workspace(), dispatch }, tab.id, "notes");
  const open = new OpenScreens(() => bench.client);
  open.keep([{ tabId: tab.id, screen: SCREEN, isShown: true }]);
  await bench.settle();
  const tell = (session: string, update: Partial<ScreenUpdate>) =>
    act(async () => {
      bench.tell(session, { update: { version: 1, answers: 0, whole: true, ...update } });
      await bench.settle();
    });
  const draw = (session: string, ...elements: ScreenElement[]) => tell(session, { elements });
  await draw("s1", ...elements);
  const context = {
    screenOf: () => SCREEN,
    open,
    changed: fakeChangedTexts(),
    input: "fine" as const,
    keymap: buildKeymap({}),
  };
  const zones = new DropZones();
  renderWithApp(
    <DropStateContext.Provider value={{ zones, highlight: null, dragging: false }}>
      <FrameDeskProvider value={new FrameDesk()}>
        <ScreensProvider value={context}>
          <ViewersProvider value={{ commandOn: () => undefined } as unknown as ViewersView}>
            <ScreenTab
              tab={activeTab(workspace())}
              form="panel"
              active
              focusToken={0}
              name="a.txt"
              screen={SCREEN}
              icon="file"
            />
          </ViewersProvider>
        </ScreensProvider>
      </FrameDeskProvider>
    </DropStateContext.Provider>,
  );
  const pass = (ms: number) =>
    act(async () => {
      vi.advanceTimersByTime(ms);
      await bench.pass(ms);
    });
  const end = (session: string) => act(async () => bench.tell(session, { ended: { error: crash(100) } }));
  return {
    bench,
    tabId: tab.id,
    zones,
    tell,
    draw,
    pass,
    end,
    /** The tab is closed: its drawing goes first. */
    close: () =>
      act(async () => {
        cleanup();
        open.keep([]);
        await bench.settle();
      }),
    /** Its plugin ends until fdash tries no more; the next session is the sixth. */
    giveUp: async () => {
      for (let attempt = 1; attempt <= 5; attempt += 1) {
        await end(`s${attempt}`);
        if (attempt < 5) await pass(5_000);
      }
    },
  };
}

type Shown = Awaited<ReturnType<typeof show>>;
const press = (name: string) => act(async () => void fireEvent.click(screen.getByRole("button", { name })));

it.each([
  {
    by: "itself",
    back: async ({ end, pass, draw }: Shown) => {
      await end("s1");
      await pass(500);
      await draw("s2", remove("b"), root("0"));
    },
  },
  ...["Retry", "Begin anew"].map((by) => ({
    by,
    back: async ({ giveUp, draw, bench }: Shown) => {
      bench.state = { step: 2 };
      await giveUp();
      const dialog = within(screen.getByRole("alertdialog", { name: "Delete a" }));
      await act(async () => {
        fireEvent.click(dialog.getByRole("button", { name: by }));
        await bench.settle();
      });
      await draw("s6", remove("b"), root("0"));
    },
  })),
])("closes a question that a plugin back by $by never asked", async ({ back }) => {
  const shown = await show(remove("a"), root("0"));
  await press("Delete a");
  await back(shown);
  expect(screen.getByRole("button", { name: "Delete b" })).toBeTruthy();
  expect(screen.queryByRole("alertdialog")).toBeNull();
  expect(screen.getByRole("alert").textContent).toContain("“Delete a” was not done");
  expect(shown.bench.said).toEqual([]);
});

it("closes a question of another session also when the button looks the same", async () => {
  const { bench, end, pass, draw } = await show(remove("a"), root("0"));
  await press("Delete a");
  await end("s1");
  await pass(500);
  await draw("s2", remove("a"), root("0"));
  expect(screen.queryByRole("alertdialog")).toBeNull();
  expect(bench.said).toEqual([]);
});

const button = (
  id: string,
  more: Partial<Extract<ScreenElement, { type: "button" }>> = {},
): ScreenElement => ({
  ...{ type: "button", id, label: id },
  ...more,
});
const SONGS: ScreenElement = {
  ...{ type: "table", id: "songs", label: "Songs", rowCount: 2 },
  columns: [{ key: "t", title: "Title", editable: true, sortable: true }],
};
const rowsOf = (...rows: ScreenRow[]) => [{ table: "songs", from: 0, rows }];
const song = (key: string): ScreenRow => ({ key, cells: [`Song ${key}`] });
const editor = () => screen.getByRole("textbox", { name: "Title" });

/** A table whose cell of the first row is edited. */
async function editing() {
  const shown = await show(SONGS, root("songs"));
  const songs = [SONGS, root("songs")];
  await shown.tell("s1", {
    version: 2,
    whole: undefined,
    elements: [],
    rows: rowsOf(song("a"), song("b")),
  });
  const edit = async () => {
    await act(async () => void fireEvent.doubleClick(screen.getByRole("gridcell", { name: "Song a" })));
  };
  return { ...shown, songs, edit };
}
const typeInCell = (value: string) => act(async () => void fireEvent.change(editor(), { target: { value } }));
const leaveCell = () => act(async () => void fireEvent.keyDown(editor(), { key: "Enter" }));

it("keeps what is typed into a cell while its plugin is away, and sends it when that is back", async () => {
  const { bench, end, pass, tell, songs, edit } = await editing();
  await end("s1");
  await edit();
  await typeInCell("Morning");
  await leaveCell();
  expect(screen.getByRole("gridcell", { name: "Morning" })).toBeTruthy();
  await pass(500);
  await tell("s2", { elements: songs, rows: rowsOf(song("b"), song("a")) });
  expect(bench.said.filter(({ type }) => type === "edit")).toMatchObject([
    { id: "songs", row: "a", column: "t", value: "Morning" },
  ]);
  expect(screen.queryByRole("alert")).toBeNull();
});

it("goes on with a cell whose edit began before its plugin was away, and says when its row is gone", async () => {
  const { bench, end, pass, tell, songs, edit } = await editing();
  await edit();
  await end("s1");
  await typeInCell("Morning");
  await act(async () => void fireEvent.blur(editor()));
  await pass(500);
  await tell("s2", { elements: songs, rows: rowsOf(song("c"), song("b")) });
  expect(bench.said.filter(({ type }) => type === "edit")).toEqual([]);
  expect(screen.getByRole("alert").textContent).toContain("Morning");
});

it("tells of a cell that is still edited when its tab is closed while its plugin is away", async () => {
  const { bench, end, edit, close } = await editing();
  await edit();
  await typeInCell("Morning");
  await end("s1");
  await close();
  await act(async () => void vi.advanceTimersByTime(10_000));
  expect(bench.told).toMatchObject([{ kind: "notStored", text: "Morning" }]);
});

it("writes a cell that is still edited into no other table that has its place", async () => {
  const { bench, end, pass, tell, edit } = await editing();
  await edit();
  await typeInCell("Morning");
  await end("s1");
  await pass(500);
  const albums = { ...SONGS, label: "Albums" } as ScreenElement;
  await tell("s2", { elements: [albums, root("songs")], rows: rowsOf(song("a"), song("b")) });
  expect(screen.queryByRole("textbox")).toBeNull();
  expect(bench.said.filter(({ type }) => type === "edit")).toEqual([]);
  expect(screen.getByRole("alert").textContent).toContain("Morning");
});

it("tells of what is pasted while its plugin is away", async () => {
  const { end } = await editing();
  await end("s1");
  const clipboardData = { getData: () => "One\nTwo" };
  await act(async () => void fireEvent.paste(screen.getByRole("grid", { name: "Songs" }), { clipboardData }));
  expect(screen.getByRole("alert").textContent).toContain("One");
});

it("asks a plugin that is back for the rows in view", async () => {
  const { bench, end, pass, tell, songs } = await editing();
  const [table = root()] = songs;
  const long = [{ ...table, rowCount: 1_000 } as ScreenElement, root("songs")];
  await tell("s1", { version: 3, elements: long });
  const grid = screen.getByRole("grid", { name: "Songs" });
  grid.scrollTop = 12_000;
  await act(async () => void fireEvent.scroll(grid));
  await pass(500);
  const asked = () =>
    bench.sent.flatMap(({ session, messages }) => messages.map((one) => [session, one.type]));
  expect(asked()).toContainEqual(["s1", "rows"]);
  await end("s1");
  await pass(500);
  await tell("s2", { elements: long });
  expect(asked()).toContainEqual(["s2", "rows"]);
});

it("tells of a text typed in a dialog that is not there again", async () => {
  const dialog: ScreenElement[] = [
    { type: "dialog", id: "ask", title: "New song", children: ["name"] },
    { type: "textField", id: "name", label: "Name", value: "" },
  ];
  const { end, pass, draw } = await show(...dialog, root("ask"));
  await end("s1");
  await act(
    async () =>
      void fireEvent.change(screen.getByRole("textbox", { name: "Name" }), { target: { value: "Morning" } }),
  );
  await pass(500);
  await draw("s2", button("Next"), root("Next"));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(screen.getByRole("alert").textContent).toContain("“Name”: Morning");
});

it("keeps a border where it was put while its plugin was away, and tells of it once", async () => {
  const row: ScreenElement[] = [
    { type: "row", id: "row", children: ["l", "border", "r"] },
    { type: "text", id: "l", text: "left" },
    { type: "splitter", id: "border", value: 50 },
    { type: "text", id: "r", text: "right" },
    root("row"),
  ];
  const { bench, end, pass, draw } = await show(...row);
  const border = () => screen.getByRole("separator").getAttribute("aria-valuenow");
  await end("s1");
  await act(async () => void fireEvent.keyDown(screen.getByRole("separator"), { key: "ArrowRight" }));
  await act(async () => void vi.advanceTimersByTime(400));
  expect(border()).toBe("55");
  await pass(500);
  await draw("s2", ...row);
  expect(border()).toBe("55");
  expect(bench.said).toMatchObject([{ type: "change", id: "border", value: 55 }]);
  // Perhaps it is what ends the plugin.
  await end("s2");
  await pass(5_000);
  await draw("s3", ...row);
  expect(border()).toBe("50");
  expect(screen.queryByRole("alert")).toBeNull();
});

/** Whatever needs the plugin, once, and beside it what fdash does itself. */
const EVERYTHING: readonly ScreenElement[] = [
  button("Go"),
  button("Rare", { show: "never" }),
  button("Seldom", { show: "never" }),
  { type: "menu", id: "tools", children: ["Go", "Rare"] },
  { type: "menu", id: "others", children: ["Seldom"] },
  { type: "bar", id: "bar", children: ["others", "wrap"] },
  { type: "checkbox", id: "wrap", label: "Wrap", value: false },
  { type: "progress", id: "work", label: "Work", cancellable: true },
  { type: "cards", id: "cards", label: "Books", items: [{ key: "x", title: "Emma" }] },
  {
    ...{ type: "table", id: "songs", label: "Songs", rowCount: 2, selection: "rows", followsCursor: true },
    columns: [
      { key: "t", title: "Title", sortable: true },
      { key: "n", title: "Number" },
    ],
  },
  root("tools", "bar", "work", "cards", "songs"),
];
const EVERY_ROW: ScreenRow = {
  ...{ key: "a", cells: ["Song a", "1"], collapsed: false, selected: false },
  actions: [{ id: "0", label: "Play" }],
};

/** What a reader of the screen hears of the row under the cursor. */
const rowAtCursor = () => {
  const grid = screen.getByRole("treegrid", { name: "Songs" });
  const id = grid.getAttribute("aria-activedescendant");
  return screen.getAllByRole("row").find((row) => row.id === id)?.textContent;
};

it("rests all that needs its plugin, in bars, menus, cards and tables, and nothing else", async () => {
  const { bench, end, tell } = await show(...EVERYTHING);
  await tell("s1", { version: 2, elements: [...EVERYTHING], rows: rowsOf(EVERY_ROW, song("b")) });
  const buttons = () =>
    screen
      .getAllByRole("button")
      .map((one) => [
        one.textContent || one.getAttribute("aria-label"),
        one.getAttribute("aria-disabled") === "true",
      ]);
  expect(buttons().filter(([, rests]) => rests)).toEqual([]);
  const said = () => bench.said.filter(({ type }) => type !== "rows" && type !== "cursor");
  await end("s1");
  // What opens a menu, and a switch, are fdash's own.
  const own = buttons()
    .filter(([, rests]) => !rests)
    .map(([name]) => name);
  expect(own).toEqual(["More", "More", "Wrap", "Actions"]);
  for (const one of screen.getAllByRole("button"))
    if (one.getAttribute("aria-disabled") === "true") fireEvent.click(one);
  for (const [at, name] of [
    [0, "Rare"],
    [1, "Seldom"],
  ] as const) {
    fireEvent.click(screen.getAllByRole("button", { name: "More" })[at] ?? expect.fail("no menu"));
    const item = screen.getByRole("menuitem", { name });
    expect(item.getAttribute("aria-disabled")).toBe("true");
    fireEvent.click(item);
    // It stays open, as nothing was chosen.
    expect(screen.getByRole("menuitem", { name })).toBeTruthy();
    fireEvent.keyDown(item, { key: "Escape" });
  }
  fireEvent.click(screen.getByRole("button", { name: "Actions" }));
  expect(screen.getByRole("menuitem", { name: "Play" }).getAttribute("aria-disabled")).toBe("true");
  fireEvent.keyDown(screen.getByRole("menuitem", { name: "Play" }), { key: "Escape" });
  fireEvent.keyDown(screen.getByRole("group", { name: "a.txt" }), { key: "1" });
  // The cursor needs no plugin.
  expect(rowAtCursor()).toContain("Song a");
  fireEvent.keyDown(screen.getByRole("treegrid", { name: "Songs" }), { key: "ArrowDown" });
  expect(rowAtCursor()).toContain("Song b");
  await act(async () => bench.settle());
  expect(said()).toEqual([]);
});

it("rests the answer of a question while its plugin is away", async () => {
  const { end } = await show(remove("a"), root("0"));
  await press("Delete a");
  await end("s1");
  const dialog = within(screen.getByRole("alertdialog"));
  expect(dialog.getByRole("button", { name: "Delete a" }).getAttribute("aria-disabled")).toBe("true");
  fireEvent.click(dialog.getByRole("button", { name: "Cancel" }));
  expect(screen.queryByRole("alertdialog")).toBeNull();
});

const words = () =>
  screen.queryAllByRole("status").find(({ textContent }) => textContent.includes("The plugin starts again"));

it("says at once why it takes no files while its plugin is away, and takes them when that is back", async () => {
  const { bench, tabId, zones, end, pass, draw } = await show(button("Next"), root("Next"));
  const file = {
    path: { rootId: "media", segments: ["b.txt"] },
    displayName: "b.txt",
    kind: "file",
  } as const;
  const drop = () => act(async () => zones.give(tabId, [file] as never));
  await end("s1");
  expect(words()).toBeUndefined();
  await drop();
  expect(words()).toBeDefined();
  await pass(500);
  await draw("s2", button("Next"), root("Next"));
  expect(words()).toBeUndefined();
  expect(bench.said).toEqual([]);
  await drop();
  expect(bench.said).toMatchObject([{ type: "files" }]);
});

it("says what is the matter outside of what is busy, and takes the words back", async () => {
  const { end, pass, draw } = await show(button("Next"), root("Next"));
  await end("s1");
  await pass(1_000);
  const busy = screen.getByTestId("screen-drawing");
  expect(busy.getAttribute("aria-busy")).toBe("true");
  expect(within(busy).getByRole("button", { name: "Next" })).toBeTruthy();
  expect(words()).toBeDefined();
  expect(within(busy).queryAllByRole("status")).toEqual([]);
  await draw("s2", button("Next"), root("Next"));
  expect(words()).toBeUndefined();
});
