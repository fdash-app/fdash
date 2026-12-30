// @vitest-environment happy-dom
import {
  SCREEN_BAR_PARTS,
  SCREEN_LINE_PARTS,
  SCREEN_MENU_PARTS,
  type ScreenElement,
  type ScreenElementOf,
  type ScreenElementType,
  type ScreenMessage,
  type ScreenRow,
} from "@fdash-app/contracts";
import {
  buildKeymap,
  type InputMode,
  OpenScreens,
  type ScreenClient,
  type ScreenOption,
  ScreenSession,
  type ScreenView,
  shortcutId,
} from "@fdash-app/web-core";
import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { useSyncExternalStore } from "react";
import { afterEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { ScreensProvider } from "../../features/screens/screens-context.ts";
import { fakeChangedTexts } from "../../test-support/fake-changed-texts.ts";
import { renderWithApp } from "../../test-support/render.tsx";
import { ScreenBoundary } from "./screen-boundary.tsx";
import { ScreenDrawing } from "./screen-drawing.tsx";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const SCREEN = { id: "books", pluginId: "shelf", pluginName: "Shelf", pluginVersion: "1" } as ScreenOption;
const field = (id: string, value = ""): ScreenElement => ({
  type: "textField",
  id,
  label: id,
  value,
  keyed: true,
  key: id.toLowerCase(),
});
/** What the user has for the shortcuts of the screen. */
const KEYMAP = buildKeymap({
  [shortcutId(SCREEN.id, "next")]: ["N"],
  [shortcutId(SCREEN.id, "wrap")]: ["Alt+Z"],
  [shortcutId(SCREEN.id, "find")]: ["Ctrl+F"],
  [shortcutId(SCREEN.id, "previous")]: ["Shift+Enter"],
  [shortcutId(SCREEN.id, "all")]: ["Ctrl+Enter"],
});
const root = (...children: string[]): ScreenElement => ({ type: "screen", id: "root", children });

function Drawn(props: {
  readonly client: ScreenClient;
  readonly subscribe: (draw: () => void) => () => void;
  readonly view: () => ScreenView;
  readonly width: number;
  readonly isAway?: boolean;
}) {
  const view = useSyncExternalStore(props.subscribe, props.view);
  return (
    <ScreenBoundary client={props.client}>
      <ScreenDrawing
        tabId="1"
        screen={SCREEN}
        client={props.client}
        view={view}
        isActive
        isAway={props.isAway === true}
        words={null}
        width={props.width}
      />
    </ScreenBoundary>
  );
}

/** Draws the screen of a session whose plugin is the test. */
function show(...elements: ScreenElement[]) {
  return showOn("fine", ...elements);
}

function showOn(input: InputMode, ...elements: ScreenElement[]) {
  const said: ScreenMessage[] = [];
  const drawn = new Set<() => void>();
  const session = new ScreenSession(
    (message) => said.push({ ...message, n: said.length + 1 }),
    () => {
      for (const draw of drawn) draw();
    },
  );
  const notDrawn = vi.fn<(problem: string) => void>();
  const client = { session, typing: session, notDrawn } as unknown as ScreenClient;
  let version = 0;
  const update = (next: readonly ScreenElement[], rows: readonly ScreenRow[] = []) => {
    version += 1;
    session.update({
      version,
      answers: said.length,
      ...(version === 1 ? { whole: true } : {}),
      elements: [...next],
      ...(rows.length === 0 ? {} : { rows: [{ table: "songs", from: 0, rows: [...rows] }] }),
    });
  };
  update(elements);
  const open = new OpenScreens(() => client);
  const context = { screenOf: () => SCREEN, open, changed: fakeChangedTexts(), input, keymap: KEYMAP };
  const subscribe = (draw: () => void) => {
    drawn.add(draw);
    return () => drawn.delete(draw);
  };
  const drawing = (width: number, isAway = false) => (
    <ScreensProvider value={context}>
      <Drawn client={client} subscribe={subscribe} view={() => session.view} width={width} isAway={isAway} />
    </ScreensProvider>
  );
  const { rerender } = renderWithApp(drawing(60), {
    pluginAssetUrl: (_plugin, _version, path) => `https://shelf.test/${path}`,
  });
  return {
    /** Gives the tab another width, in rem. */
    inWidth: (width: number) => rerender(drawing(width)),
    /** The plugin hears nothing from now on. */
    goAway: () => rerender(drawing(60, true)),
    said,
    moved: () => open.bordersOf("1"),
    session,
    notDrawn,
    update: (next: readonly ScreenElement[], rows?: readonly ScreenRow[]) => act(() => update(next, rows)),
  };
}

const DIALOG: ScreenElement = { type: "dialog", id: "sure", title: "Sign in again", children: ["yes"] };
const YES: ScreenElement = { type: "button", id: "yes", label: "Yes", style: "primary" };

const SONGS: ScreenElement = {
  type: "table",
  id: "songs",
  label: "Songs",
  columns: [{ key: "t", title: "Title" }],
  rowCount: 2,
  followsCursor: true,
};
const SONG_ROWS: readonly ScreenRow[] = ["a", "b"].map((key) => ({ key, cells: [key] }));
/** The details of a song, with its title to type in. */
const details = (key: string, value: string): ScreenElement[] => [
  { type: "textField", id: `row.details${key}.0`, label: "Title", value },
  {
    type: "details",
    id: "details",
    open: true,
    record: key,
    title: key,
    children: [`row.details${key}.0`],
  },
  { type: "row", id: "row", children: ["songs", "details"] },
];

describe("a described screen", () => {
  it("leaves the focus in a field when another one appears before it", () => {
    const { update } = show(field("Title"), root("Title"));
    const title = screen.getByRole("textbox", { name: "Title" });
    title.focus();
    update([field("Artist"), root("Artist", "Title")]);
    expect(screen.getByRole("textbox", { name: "Artist" })).toBeDefined();
    expect(title.ownerDocument.activeElement).toBe(title);
  });

  it("keeps the focus in a field of the details, with the letters typed before the next record was there", () => {
    const { said, session, update } = show(SONGS, ...details("a", "First"), root("row"));
    update([], SONG_ROWS);
    const title = screen.getByRole<HTMLInputElement>("textbox", { name: "Title" });
    act(() => session.cursorTo("songs", 1));
    title.focus();
    title.setSelectionRange(1, 1);
    title.dispatchEvent(new InputEvent("beforeinput", { bubbles: true }));
    fireEvent.input(title, { target: { value: "F-irst", selectionStart: 2, selectionEnd: 2 } });
    expect(title.value).toBe("F-irst");
    update(details("b", "Second"));
    expect(screen.getByRole("textbox", { name: "Title" })).toBe(title);
    expect(title.ownerDocument.activeElement).toBe(title);
    expect([title.value, title.selectionStart]).toEqual(["S-econd", 2]);
    expect(said.at(-1)).toMatchObject({ type: "change", id: "row.detailsb.0", value: "S-econd" });
  });

  it("keeps all of a field selected for the next record, before the browser has told of the selection", () => {
    const { update } = show(SONGS, ...details("a", "First"), root("row"));
    update([], SONG_ROWS);
    const title = screen.getByRole<HTMLInputElement>("textbox", { name: "Title" });
    title.focus();
    // No `selectionchange` here: a browser sends it in a task of its own, and the next record may come before it.
    title.select();
    update(details("b", "Second"));
    expect([title.value, title.selectionStart, title.selectionEnd]).toEqual(["Second", 0, 6]);
    title.setSelectionRange(1, 3);
    update(details("a", "First"));
    expect(title.selectionStart).toBe(title.selectionEnd);
  });

  it("leaves what an undo brought back in the field of the next record", () => {
    const { session, update } = show(SONGS, ...details("a", "First"), root("row"));
    update([], SONG_ROWS);
    const title = screen.getByRole<HTMLInputElement>("textbox", { name: "Title" });
    const type = (from: number, value: string, selectionStart: number, selectionEnd: number) => {
      title.setSelectionRange(from, title.value.length);
      title.dispatchEvent(new InputEvent("beforeinput", { bubbles: true }));
      fireEvent.input(title, { target: { value, selectionStart, selectionEnd } });
    };
    act(() => session.cursorTo("songs", 1));
    title.focus();
    type(0, "", 0, 0);
    // The browser chooses all that comes back.
    type(0, "First", 0, 5);
    expect(title.value).toBe("First");
    update(details("b", "Second"));
    expect(title.value).toBe("First");
  });

  it("says whose dialog it is, and closes it although the plugin keeps it", async () => {
    const { said, update } = show(DIALOG, YES, root("sure"));
    const dialog = screen.getByRole("dialog", { name: "Sign in again" });
    expect(dialog.textContent).toContain("From the plugin Shelf");
    fireEvent.keyDown(dialog, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(said).toMatchObject([{ type: "dismiss", id: "sure" }]);
    update([{ ...DIALOG, title: "Really?" }]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("does not put the focus on the main button of a dialog that came by itself", () => {
    const { update } = show(root());
    update([DIALOG, YES, root("sure")]);
    const button = screen.getByRole("button", { name: "Yes" });
    expect(button.ownerDocument.activeElement).not.toBe(button);
  });

  describe("a question before a press", () => {
    const button = (id: string, what: string): ScreenElement => ({
      ...{ type: "button", id, label: `Delete ${what}`, confirm: `Delete ${what} for ever?` },
    });
    const ask = (name: string) => {
      fireEvent.click(screen.getByRole("button", { name }));
      return within(screen.getByRole("alertdialog", { name }));
    };

    it("is closed when its button became another one, and says so", () => {
      const { said, update } = show(button("0", "a"), root("0"));
      ask("Delete a");
      update([button("0", "b")]);
      expect(screen.queryByRole("alertdialog")).toBeNull();
      expect(screen.getByRole("alert").textContent).toContain("“Delete a” was not done");
      expect(said).toEqual([]);
      // The next question is another matter.
      ask("Delete b");
      expect(screen.queryByRole("alert")).toBeNull();
    });

    it("says in the dialog that covers the screen that it was closed", () => {
      const sure: ScreenElement = { type: "dialog", id: "sure", title: "Songs", children: ["0"] };
      const { update } = show(sure, button("0", "a"), root("sure"));
      ask("Delete a");
      update([button("0", "b")]);
      const dialog = () => screen.getByRole("dialog", { name: "Songs" });
      expect(within(dialog()).getByRole("alert").textContent).toContain("“Delete a” was not done");
      // Without the dialog it stands on the screen.
      fireEvent.keyDown(dialog(), { key: "Escape" });
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(screen.getByRole("alert").textContent).toContain("“Delete a” was not done");
    });

    it("is closed when its button went or is off", () => {
      const { update, session } = show(button("0", "a"), root("0"));
      ask("Delete a");
      update([{ ...button("0", "a"), disabled: true } as ScreenElement]);
      expect(screen.queryByRole("alertdialog")).toBeNull();
      update([button("0", "a")]);
      ask("Delete a");
      act(() => void session.update({ version: 4, answers: 0, removed: ["0"], elements: [root()] }));
      expect(screen.queryByRole("alertdialog")).toBeNull();
    });

    it("is answered for the drawing it was asked in, though the rest is drawn anew", () => {
      const { said, update } = show(button("0", "a"), field("Title"), root("0", "Title"));
      const question = ask("Delete a");
      update([field("Title", "News")]);
      fireEvent.click(question.getByRole("button", { name: "Delete a" }));
      expect(said).toMatchObject([{ type: "press", id: "0", seen: 1 }]);
    });

    it("is closed when its row went, and answered when that only moved", () => {
      const row = (key: string): ScreenRow => ({
        key,
        cells: [key],
        actions: [{ id: "0", label: "Delete", confirm: `Delete ${key}?` }],
      });
      const drawn = show(SONGS, root("songs"));
      drawn.update([], [row("a"), row("b")]);
      const askOf = (index: number) => {
        const button = screen.getAllByRole("button", { name: "Actions" })[index];
        fireEvent.click(button ?? expect.fail("no such row"));
        fireEvent.click(screen.getByRole("menuitem", { name: "Delete" }));
        return within(screen.getByRole("alertdialog", { name: "Delete" }));
      };
      const question = askOf(0);
      drawn.update([], [row("b"), row("a")]);
      fireEvent.click(question.getByRole("button", { name: "Delete" }));
      const presses = () => drawn.said.filter(({ type }) => type === "press");
      expect(presses()).toMatchObject([{ id: "songs", row: "a", action: "0", seen: 2 }]);
      askOf(1);
      drawn.update([], [row("b"), row("c")]);
      expect(screen.queryByRole("alertdialog")).toBeNull();
      expect(presses()).toHaveLength(1);
    });
  });

  it("tells what fdash could not store until the user has read it", async () => {
    const { session } = show(root());
    act(() => session.tell({ kind: "notStored", label: "Title", text: "Aliens" }));
    expect(screen.getByRole("alert").textContent).toContain("This was not stored in “Title”: Aliens");
    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
  });

  it.each([
    { input: "fine" as const, said: [{ type: "select", row: "b", only: true }] },
    { input: "coarse" as const, said: [] },
  ])("begins a new selection with a click, but not with a tap ($input)", ({ input, said }) => {
    const table: ScreenElement = {
      type: "table",
      id: "songs",
      label: "Songs",
      columns: [{ key: "t", title: "Title" }],
      rowCount: 2,
      selection: "rows",
    };
    const drawn = showOn(input, table, root("songs"));
    const row = (key: string, selected: boolean) => ({ key, cells: [key], selected });
    drawn.update([], [row("a", true), row("b", false)]);
    fireEvent.click(screen.getByRole("gridcell", { name: "b" }));
    expect(drawn.said.filter(({ type }) => type === "select")).toMatchObject(said);
  });

  it("shows the cursor of a table that was scrolled away when a key asks for it", () => {
    vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(300);
    const keys = Array.from({ length: 90 }, (_, index) => `song ${index}`);
    const table: ScreenElement = {
      type: "table",
      id: "songs",
      label: "Songs",
      columns: [{ key: "t", title: "Title", editable: true }],
      rowCount: keys.length,
    };
    const { update } = show(table, root("songs"));
    update(
      [],
      keys.map((key) => ({ key, cells: [key] })),
    );
    const grid = screen.getByRole("grid", { name: "Songs" });
    for (const key of ["Home", "F2"]) {
      fireEvent.scroll(grid, { target: { scrollTop: 1000 } });
      expect(grid.scrollTop).toBe(1000);
      fireEvent.keyDown(grid, { key });
      expect(grid.scrollTop).toBe(0);
    }
  });

  it("says below a table what is wrong with the cell under the cursor", () => {
    const table: ScreenElement = {
      type: "table",
      id: "songs",
      label: "Songs",
      columns: [{ key: "t", title: "Title", editable: true }],
      rowCount: 1,
    };
    const { update } = show(table, root("songs"));
    const problem = screen.getByRole("status", { name: "Problem of the row" });
    expect(problem.textContent).toBe("");
    update([], [{ key: "a", cells: [{ text: "bad", error: "Not this one." }] }]);
    expect(problem.textContent).toBe("Title: Not this one.");
  });

  it("shows the keys of a shortcut at its element, and does with them what the element does", () => {
    const next: ScreenElement = { type: "button", id: "next", label: "Next", shortcut: "next" };
    const { said, update } = show(
      next,
      { type: "button", id: "drop", label: "Drop", shortcut: "drop" },
      { type: "checkbox", id: "wrap", label: "Wrap", value: false, shortcut: "wrap" },
      { type: "button", id: "back", label: "Back", shortcut: "undo" },
      { ...root("next", "drop", "wrap", "back"), shortcuts: ["find"] } as ScreenElement,
    );
    const button = screen.getByRole("button", { name: "Next" });
    const wrap = screen.getByRole("checkbox", { name: "Wrap" });
    expect(button.getAttribute("aria-keyshortcuts")).toBe("N");
    expect(button.title).toBe("Next (N)");
    expect(wrap.getAttribute("aria-keyshortcuts")).toBe("Alt+Z");
    // It has no keys now.
    expect(screen.getByRole("button", { name: "Drop" }).getAttribute("aria-keyshortcuts")).toBeNull();
    /** Whether fdash hears nothing of the press. */
    const isTaken = (code: string, more: object = {}) =>
      !fireEvent.keyDown(wrap, { code, key: code.replace("Key", "").toLowerCase(), ...more });
    expect(isTaken("KeyN")).toBe(true);
    expect(isTaken("KeyZ", { altKey: true })).toBe(true);
    expect(isTaken("KeyF", { ctrlKey: true })).toBe(true);
    expect(isTaken("KeyZ", { ctrlKey: true })).toBe(true);
    expect(isTaken("KeyG", { ctrlKey: true })).toBe(false);
    const all = [
      { type: "press", id: "next" },
      { type: "change", id: "wrap", value: true },
      { type: "shortcut", id: "root", name: "find" },
      { type: "press", id: "back" },
    ];
    expect(said).toMatchObject(all);
    // Held down it is still the screen's, but nothing happens again; and nothing at all while it is disabled.
    expect(isTaken("KeyN", { repeat: true })).toBe(true);
    update([{ ...next, disabled: true }]);
    expect(isTaken("KeyN")).toBe(true);
    expect(said).toHaveLength(all.length);
  });

  it("repeats with a held key only what says so and is not dangerous, and only as far as the plugin follows", () => {
    const button = (id: string, more: object) =>
      ({ type: "button", id, label: id, ...more }) as Extract<ScreenElement, { type: "button" }>;
    const { said, update } = show(
      button("step", { shortcut: "next", repeats: true }),
      button("once", {}),
      button("danger", { repeats: true, style: "danger" }),
      { ...root("step", "once", "danger"), shortcuts: ["find"], repeats: ["find"] } as ScreenElement,
    );
    /** Answers whether the browser may go on with it. */
    const press = (name: string, key: object, repeat = true) =>
      fireEvent.keyDown(screen.getByRole("button", { name }), { repeat, ...key });
    const enter = { code: "Enter", key: "Enter" };
    const n = { code: "KeyN", key: "n" };
    // Held since before the focus came here.
    press("step", n);
    expect(press("step", enter)).toBe(false);
    expect(said).toEqual([]);
    press("step", n, false);
    update([]);
    press("step", n);
    expect(said).toMatchObject([
      { type: "press", id: "step" },
      { type: "press", id: "step", held: true },
    ]);
    // Not answered yet.
    press("step", n);
    expect(said).toHaveLength(2);
    update([]);
    // Enter was not pressed on this one; then it is.
    press("step", enter);
    expect(said).toHaveLength(2);
    expect(press("step", enter, false)).toBe(true);
    press("step", enter);
    expect(said).toHaveLength(3);
    update([]);
    press("step", { ...enter, ctrlKey: true }, false);
    press("step", { ...enter, ctrlKey: true });
    // The browser itself would press these again.
    for (const name of ["once", "danger"]) {
      press(name, enter, false);
      expect(press(name, enter)).toBe(false);
    }
    expect(said).toHaveLength(3);
    const f = { code: "KeyF", key: "f", ctrlKey: true };
    press("once", f, false);
    update([]);
    press("once", f);
    expect(said.at(-1)).toMatchObject({ type: "shortcut", name: "find", held: true });
    update([]);
    // A press elsewhere ends it.
    fireEvent.keyDown(screen.getByRole("button", { name: "once" }).ownerDocument.body, {
      code: "KeyG",
      key: "g",
    });
    press("once", f);
    expect(said).toHaveLength(5);
  });

  it("leaves an Enter in a field to a shortcut only where the screen has it, and never from an open dialog", () => {
    const { said, update } = show(
      { ...field("Find"), submits: true } as ScreenElement,
      { ...field("Text"), submits: true, multiline: true } as ScreenElement,
      { ...root("Find", "Text"), shortcuts: ["previous", "all"] } as ScreenElement,
    );
    const enter = (name: string, more: object = {}) =>
      fireEvent.keyDown(screen.getByRole("textbox", { name }), { code: "Enter", key: "Enter", ...more });
    enter("Find");
    enter("Find", { shiftKey: true });
    enter("Find", { ctrlKey: true });
    // No shortcut has it.
    enter("Find", { altKey: true });
    // Begins a line, so the browser gets it.
    expect(enter("Text", { shiftKey: true })).toBe(true);
    enter("Text", { ctrlKey: true });
    const all = [
      { type: "submit", id: "Find" },
      { type: "shortcut", id: "root", name: "previous" },
      { type: "shortcut", id: "root", name: "all" },
      { type: "submit", id: "Find" },
      { type: "submit", id: "Text" },
    ];
    expect(said).toMatchObject(all);
    // Neither the screen's own shortcuts nor its elements are there now.
    update([
      { type: "dialog", id: "ask", title: "Ask", children: ["Name"] },
      { ...field("Name"), submits: true } as ScreenElement,
      { ...root("Find", "Text", "ask"), shortcuts: ["previous", "all"] } as ScreenElement,
    ]);
    enter("Name", { shiftKey: true });
    expect(said.slice(all.length)).toMatchObject([{ type: "submit", id: "Name" }]);
    update([root("Find", "Text")]);
    enter("Find", { shiftKey: true });
    expect(said.at(-1)).toMatchObject({ type: "submit", id: "Find" });
  });

  it("does nothing with the shortcut of what the details lie over, and takes the one in them", () => {
    const button = (id: string, shortcut: string): ScreenElement => ({
      type: "button",
      id,
      label: id,
      shortcut,
    });
    const { said, inWidth, update } = show(
      button("Earlier", "previous"),
      button("Next", "next"),
      { type: "column", id: "list", children: ["Earlier", "Next"] },
      { type: "row", id: "row", children: ["list", "about"] },
      { type: "details", id: "about", record: "a", title: "Alien", children: ["Note"], open: true },
      { ...field("Note"), submits: true } as ScreenElement,
      root("row"),
    );
    const enter = () =>
      fireEvent.keyDown(screen.getByRole("textbox", { name: "Note" }), {
        ...{ code: "NumpadEnter", key: "Enter", shiftKey: true },
      });
    enter();
    inWidth(20);
    enter();
    // The keys stay the screen's.
    const back = screen.getByRole("button", { name: "Back" });
    expect(fireEvent.keyDown(back, { code: "KeyN", key: "n" })).toBe(false);
    update([
      button("Before", "previous"),
      { type: "details", id: "about", record: "a", title: "Alien", children: ["Note", "Before"], open: true },
    ]);
    enter();
    expect(said).toMatchObject([
      { type: "press", id: "Earlier" },
      { type: "submit", id: "Note" },
      { type: "press", id: "Before" },
    ]);
  });

  describe("keys press the main button and choose cards only among what is drawn and not covered", () => {
    const main = (id: string): ScreenElement => ({ type: "button", id, label: id, style: "primary" });
    const cards = (id: string): ScreenElement => ({
      type: "cards",
      id,
      label: id,
      items: [{ key: "one", title: `First of ${id}` }],
    });
    const enter = (name: string, more: object = {}) =>
      fireEvent.keyDown(screen.getByRole("textbox", { name }), { code: "Enter", key: "Enter", ...more });
    const withDetails = (inside: string[], ...beside: string[]): ScreenElement[] => [
      { type: "column", id: "list", children: beside },
      { type: "details", id: "about", record: "a", title: "Alien", children: inside, open: true },
      { type: "row", id: "row", children: ["list", "about"] },
    ];
    const BAR: ScreenElement = { type: "bar", id: "end", children: ["Save"] };

    it("nothing that open details of a narrow tab cover", () => {
      const { said, inWidth } = show(
        ...[field("Note"), main("Go"), main("Save"), ...withDetails(["Note"], "Go"), BAR],
        root("row", "end"),
      );
      inWidth(20);
      enter("Note");
      enter("Note", { ctrlKey: true });
      expect(said).toEqual([]);
      inWidth(80);
      enter("Note");
      expect(said).toMatchObject([{ type: "press", id: "Go" }]);
    });

    it("what shows, where a narrow tab does not show the details", () => {
      const { said, inWidth } = show(
        ...[field("Name"), cards("Kinds"), main("Apply"), cards("Found"), main("Save"), BAR],
        ...withDetails(["Apply", "Found"], "Name", "Kinds"),
        root("row", "end"),
      );
      inWidth(20);
      const { Name, ...at } = { Name: "Name", code: "Digit1", key: "1" };
      fireEvent.click(screen.getByRole("button", { name: "Back" }));
      enter(Name);
      enter(Name, { ctrlKey: true });
      fireEvent.keyDown(screen.getByRole("button", { name: "Save" }), at);
      expect(said.slice(1)).toMatchObject([
        { type: "press", id: "Save" },
        { type: "press", id: "Save" },
        { type: "open", id: "Kinds", row: "one" },
      ]);
      inWidth(80);
      enter(Name);
      expect(said.at(-1)).toMatchObject({ type: "press", id: "Apply" });
    });

    it("nothing of an empty table that has rows, and nothing of a menu but by its own shortcut", () => {
      const table = (rowCount: number): ScreenElement => ({
        type: "table",
        id: "table",
        label: "Rows",
        columns: [{ key: "a", title: "A" }],
        rowCount,
        menu: ["Del"],
        empty: { title: "No rows", children: ["Add"] },
      });
      const { said, update } = show(
        ...[field("Name"), main("Save"), { ...main("Add"), shortcut: "next" } as ScreenElement],
        ...[{ ...main("Del"), shortcut: "wrap" } as ScreenElement, table(2)],
        root("Name", "table", "Save"),
      );
      const save = () => screen.getByRole("button", { name: "Save" });
      enter("Name");
      enter("Name", { ctrlKey: true });
      fireEvent.keyDown(save(), { code: "KeyN", key: "n" });
      expect(said).toMatchObject([
        { type: "press", id: "Save" },
        { type: "press", id: "Save" },
      ]);
      fireEvent.keyDown(save(), { code: "KeyZ", key: "z", altKey: true });
      expect(said.slice(2)).toMatchObject([{ type: "press", id: "Del" }]);
      update([table(0)]);
      enter("Name");
      fireEvent.keyDown(save(), { code: "KeyN", key: "n" });
      expect(said.slice(3)).toMatchObject([
        { type: "press", id: "Add" },
        { type: "press", id: "Add" },
      ]);
    });

    it("what is beside a folded section, and what is in it once the user opens it", () => {
      const { said } = show(
        ...[
          field("Name"),
          main("Fast"),
          { ...main("Slow"), shortcut: "next" } as ScreenElement,
          main("Save"),
        ],
        { type: "section", id: "more", title: "More", collapsed: "yes", children: ["Fast", "Slow"] },
        root("Name", "more", "Save"),
      );
      const next = () =>
        fireEvent.keyDown(screen.getByRole("button", { name: "Save" }), { code: "KeyN", key: "n" });
      enter("Name");
      enter("Name", { ctrlKey: true });
      next();
      expect(said).toMatchObject([
        { type: "press", id: "Save" },
        { type: "press", id: "Save" },
      ]);
      fireEvent.click(screen.getByRole("button", { name: "More" }));
      enter("Name", { ctrlKey: true });
      next();
      expect(said.slice(2)).toMatchObject([
        { type: "press", id: "Fast" },
        { type: "press", id: "Slow" },
      ]);
    });
  });

  it("goes into a field by its shortcut at once, also while the plugin is away, and selects its text", () => {
    const { said, goAway } = show(
      ...[field("Name", "Ann"), { ...field("Find", "old"), shortcut: "find" } as ScreenElement],
      { type: "section", id: "more", title: "More", collapsed: "yes", children: ["Find"] },
      { ...root("Name", "more"), shortcuts: ["find"] } as ScreenElement,
    );
    const press = (repeat = false) =>
      fireEvent.keyDown(screen.getByRole("textbox", { name: "Name" }), {
        ...{ code: "KeyF", key: "f", ctrlKey: true, repeat },
      });
    const find = () => screen.getByRole<HTMLInputElement>("textbox", { name: "Find" });
    expect(screen.queryByRole("textbox", { name: "Find" })).toBeNull();
    press();
    expect(find().ownerDocument.activeElement).toBe(find());
    expect([find().selectionStart, find().selectionEnd]).toEqual([0, 3]);
    expect(find().getAttribute("aria-keyshortcuts")).toBe("Control+F");
    goAway();
    act(() => screen.getByRole("textbox", { name: "Name" }).focus());
    press(true);
    expect(find().matches(":focus")).toBe(false);
    press();
    expect(find().matches(":focus")).toBe(true);
    expect(said).toEqual([]);
  });

  it.each([
    ["the field has it", "next"],
    ["the plugin puts the focus there", undefined],
  ])("types nothing of the held key that led into a field, when %s", (_, shortcut) => {
    const { session } = show(
      { ...field("Find", "old"), ...(shortcut && { shortcut }) },
      { type: "button", id: "Go", label: "Go" },
      { ...root("Find", "Go"), shortcuts: ["next"] } as ScreenElement,
    );
    const find = screen.getByRole("textbox", { name: "Find" });
    const n = { code: "KeyN", key: "n" };
    fireEvent.keyDown(screen.getByRole("button", { name: "Go" }), n);
    if (shortcut === undefined) act(() => void session.focus("find"));
    expect(find.matches(":focus")).toBe(true);
    // The browser would type it.
    expect(fireEvent.keyDown(find, { ...n, repeat: true })).toBe(false);
    expect(fireEvent.keyDown(find, n)).toBe(true);
    expect(fireEvent.keyDown(find, { ...n, repeat: true })).toBe(true);
  });

  it("opens the folded section of the arrangement that shows for the shortcut of a field in it", () => {
    show(
      { ...field("Find"), shortcut: "find" } as ScreenElement,
      { type: "button", id: "Go", label: "Go" },
      { type: "section", id: "more", title: "More", collapsed: "yes", children: ["Find"] },
      { type: "byRoom", id: "room", wide: ["Find"], narrow: ["more"] },
      { type: "row", id: "row", children: ["side", "Go"] },
      { type: "column", id: "side", children: ["room"], units: 13 },
      root("row"),
    );
    expect(screen.queryByRole("textbox", { name: "Find" })).toBeNull();
    fireEvent.keyDown(screen.getByRole("button", { name: "Go" }), { code: "KeyF", key: "f", ctrlKey: true });
    expect(screen.getByRole("textbox", { name: "Find" }).matches(":focus")).toBe(true);
  });

  it("goes into a select and a filter by their shortcuts, says their keys, and opens the page of a link", () => {
    const opened = vi.spyOn(globalThis, "open").mockReturnValue(null);
    const options = [
      { key: "a", label: "All" },
      { key: "b", label: "Best" },
    ];
    const { said } = show(
      { type: "select", id: "order", label: "Order", value: "a", options, shortcut: "find" },
      { type: "filter", id: "kind", label: "Kind", value: "b", options, shortcut: "wrap" },
      { type: "link", id: "help", label: "Help", url: "https://example.org/help", shortcut: "next" },
      root("order", "kind", "help"),
    );
    const order = screen.getByRole("combobox", { name: "Order" });
    expect([order.title, order.getAttribute("aria-keyshortcuts")]).toEqual(["Order (Ctrl+F)", "Control+F"]);
    const kind = screen.getByRole("radiogroup", { name: "Kind" });
    expect([kind.title, kind.getAttribute("aria-keyshortcuts")]).toEqual(["Kind (Alt+Z)", "Alt+Z"]);
    const help = screen.getByRole("link", { name: "Help" });
    expect([help.title, help.getAttribute("aria-keyshortcuts")]).toEqual(["Help (N)", "N"]);
    fireEvent.keyDown(help, { code: "KeyF", key: "f", ctrlKey: true });
    expect(order.ownerDocument.activeElement).toBe(order);
    // The focus of a group is that of what is chosen in it.
    fireEvent.keyDown(order, { code: "KeyZ", key: "z", altKey: true });
    expect(screen.getByRole("radio", { name: "Best" }).matches(":focus")).toBe(true);
    fireEvent.keyDown(kind, { code: "KeyN", key: "n" });
    fireEvent.keyDown(kind, { code: "KeyN", key: "n", repeat: true });
    expect(opened.mock.calls).toEqual([["https://example.org/help", "_blank", "noopener,noreferrer"]]);
    expect(said).toEqual([]);
  });

  it("gives the focus of a select behind the dots of a menu to the dots, which say its keys", () => {
    show(
      { type: "menu", id: "menu", children: ["order"] },
      {
        ...{ type: "select", id: "order", label: "Order", value: "a", options: [{ key: "a", label: "All" }] },
        ...{ show: "never", shortcut: "find" },
      },
      { type: "button", id: "go", label: "Go" },
      root("menu", "go"),
    );
    fireEvent.keyDown(screen.getByRole("button", { name: "Go" }), { code: "KeyF", key: "f", ctrlKey: true });
    const dots = screen.getByRole("button", { name: "More" });
    expect(dots.matches(":focus")).toBe(true);
    fireEvent.click(dots);
    const item = screen.getByRole("menuitem", { name: /^Order/ });
    expect(item.getAttribute("aria-keyshortcuts")).toBe("Control+F");
  });

  it("takes Ctrl+Enter in several lines that submit nothing for the button that is done", () => {
    const { said } = show(
      { ...field("Text"), multiline: true } as ScreenElement,
      { type: "button", id: "save", label: "Save", shortcut: "done" },
      root("Text", "save"),
    );
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Text" }), {
      code: "Enter",
      key: "Enter",
      ctrlKey: true,
    });
    expect(said).toMatchObject([{ type: "press", id: "save" }]);
  });

  it("submits again with a held Enter only where the field says so, begun in it, and as far as the plugin follows", () => {
    const { said, update, goAway } = show(
      { ...field("Find"), submits: true, repeats: true } as ScreenElement,
      { ...field("Name"), submits: true } as ScreenElement,
      root("Find", "Name"),
    );
    const enter = (name: string, repeat: boolean) =>
      fireEvent.keyDown(screen.getByRole("textbox", { name }), { code: "Enter", key: "Enter", repeat });
    enter("Find", true);
    expect(said).toEqual([]);
    enter("Find", false);
    // Not answered yet.
    enter("Find", true);
    expect(said).toHaveLength(1);
    update([]);
    enter("Find", true);
    expect(said).toMatchObject([
      { type: "submit", id: "Find" },
      { type: "submit", id: "Find", held: true },
    ]);
    update([]);
    enter("Name", true);
    enter("Name", false);
    update([]);
    enter("Name", true);
    expect(said).toHaveLength(3);
    // While the plugin is away Enter rests, as everything that only the plugin can do.
    goAway();
    enter("Name", false);
    enter("Find", false);
    expect(said).toHaveLength(3);
  });

  it("leaves a letter to the field it is typed into, and gives the focus to the field that is asked for once", () => {
    const { said, session, update } = show(
      { type: "button", id: "next", label: "Next", shortcut: "next" },
      root("next"),
    );
    update([field("Find", "abc"), field("Other"), root("Find", "Other", "next")]);
    const find = screen.getByRole<HTMLInputElement>("textbox", { name: "Find" });
    act(() => void session.focus("find"));
    expect(find.ownerDocument.activeElement).toBe(find);
    expect([find.selectionStart, find.selectionEnd]).toEqual([0, 3]);
    expect(fireEvent.keyDown(find, { code: "KeyN", key: "n" })).toBe(true);
    expect(said).toEqual([]);
    const other = screen.getByRole("textbox", { name: "Other" });
    act(() => other.focus());
    update([field("Find", "abcd")]);
    expect(find.ownerDocument.activeElement).toBe(other);
    act(() => void session.focus("find"));
    expect(find.ownerDocument.activeElement).toBe(find);
    // Now the user goes there: with the mouse, or with Tab.
    act(() => other.focus());
    fireEvent.click(other);
    act(() => void session.focus("find"));
    expect(find.ownerDocument.activeElement).toBe(other);
    fireEvent.click(screen.getByRole("button", { name: "Next" }));
    fireEvent.keyUp(other, { key: "Tab" });
    act(() => void session.focus("find"));
    expect(find.ownerDocument.activeElement).toBe(other);
  });

  it("forgets who wanted the focus when the field is not drawn", () => {
    const table: ScreenElement = { type: "table", id: "songs", label: "Songs", columns: [], rowCount: 0 };
    const parts = (more: { readonly open?: true }): ScreenElement[] => [
      field("Find"),
      table,
      { type: "details", id: "about", ...more, record: "1", title: "One", children: ["Find"] },
      { type: "row", id: "row", children: ["songs", "about"] },
      root("row"),
    ];
    const { session, update, inWidth } = show(...parts({}));
    inWidth(20);
    expect(screen.queryByRole("textbox", { name: "Find" })).toBeNull();
    act(() => void session.focus("find"));
    update(parts({ open: true }));
    const find = screen.getByRole("textbox", { name: "Find" });
    expect(find.ownerDocument.activeElement).not.toBe(find);
  });

  it("keeps the focus, the text and the caret when the other arrangement is used", () => {
    const { inWidth } = show(
      { type: "byRoom", id: "0", wide: ["wide"], narrow: ["narrow"] },
      { type: "bar", id: "wide", children: ["Title"] },
      { type: "column", id: "narrow", children: ["Title"] },
      field("Title", "Alien"),
      root("0"),
    );
    const before = screen.getByRole<HTMLInputElement>("textbox", { name: "Title" });
    before.focus();
    fireEvent.input(before, { target: { value: "Aliens" } });
    before.setSelectionRange(2, 4);
    inWidth(20);
    const after = screen.getByRole<HTMLInputElement>("textbox", { name: "Title" });
    expect(after).not.toBe(before);
    expect(after.ownerDocument.activeElement).toBe(after);
    expect([after.value, after.selectionStart, after.selectionEnd]).toEqual(["Aliens", 2, 4]);
  });

  it.each([
    ["when a row stands otherwise", "Two", ["left", "right"]],
    ["when the details come to lie over the screen", "Note", ["left", "about"]],
  ])("keeps the focus %s", (_, name, children) => {
    const { inWidth } = show(
      { type: "row", id: "row", children },
      { type: "column", id: "left", children: ["One"] },
      { type: "column", id: "right", children: ["Two"] },
      { type: "details", id: "about", record: "a", title: "Alien", children: ["Note"], open: true },
      field("One"),
      field("Two"),
      field("Note"),
      root("row"),
    );
    const before = screen.getByLabelText(name);
    act(() => before.focus());
    for (const width of [20, 60]) {
      inWidth(width);
      expect(screen.getByLabelText(name).matches(":focus"), `at ${width}`).toBe(true);
      expect(before.isConnected).toBe(false);
    }
  });

  it("lays the details of a row over the screen without room, and leaves the rest out of reach", () => {
    const { inWidth, said } = show(
      { type: "row", id: "row", children: ["list", "border", "about"] },
      { type: "splitter", id: "border" },
      { type: "column", id: "list", children: ["Filter"] },
      field("Filter"),
      { type: "details", id: "about", record: "a", title: "Alien", children: ["Note"], open: true },
      field("Note"),
      root("row"),
    );
    const isOutOfReach = () => screen.getByLabelText("Filter").matches("[inert] *");
    expect(screen.queryByRole("button", { name: "Back" })).toBeNull();
    expect(screen.getByRole("separator", { name: "Border between the parts" })).toBeDefined();
    expect(isOutOfReach()).toBe(false);
    inWidth(20);
    expect(isOutOfReach()).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(screen.queryByRole("region", { name: "Alien" })).toBeNull();
    expect(isOutOfReach()).toBe(false);
    expect(said).toMatchObject([{ type: "dismiss", id: "about" }]);
  });

  it("closes a panel in details that lie over the screen before them, one thing for each press of Escape", () => {
    const { inWidth, said } = show(
      { type: "row", id: "row", children: ["Filter", "about"] },
      field("Filter"),
      { type: "details", id: "about", record: "a", title: "Alien", children: ["search", "Note"], open: true },
      { type: "panel", id: "search", label: "Search", children: ["Words"] },
      field("Words"),
      field("Note"),
      root("row"),
    );
    inWidth(20);
    const note = screen.getByLabelText("Note");
    fireEvent.keyDown(note, { key: "Escape" });
    expect(screen.queryByRole("region", { name: "Search" })).toBeNull();
    // Held on, it closes nothing else, and the tab hears nothing of it.
    expect(fireEvent.keyDown(note, { key: "Escape", repeat: true })).toBe(false);
    expect(said).toMatchObject([{ type: "dismiss", id: "search" }]);
    fireEvent.keyDown(note, { key: "Escape" });
    expect(said.at(-1)).toMatchObject({ type: "dismiss", id: "about" });
  });

  const two = (type: "row" | "column", value?: number): ScreenElement[] => [
    { type, id: "area", children: ["a", "border", "b"], shares: 1 },
    { type: "column", id: "a", children: [], shares: 1 },
    { type: "column", id: "b", children: [], shares: 1 },
    { type: "splitter", id: "border", ...(value === undefined ? {} : { value }) },
  ];
  const border = () => screen.getByRole("separator", { name: "Border between the parts" });

  it.each([
    ["row", "ArrowRight"],
    ["column", "ArrowDown"],
  ] as const)("moves a border in a %s, keeps it with the tab, and puts it back", (type, key) => {
    const { moved, said, inWidth } = show(...two(type), root("area"));
    expect(border().getAttribute("aria-valuenow")).toBe("50");
    fireEvent.keyDown(border(), { key });
    fireEvent.keyDown(border(), { key });
    expect(border().getAttribute("aria-valuenow")).toBe("60");
    expect(Object.values(moved()).map(Math.round)).toEqual([60]);
    if (type === "row") {
      inWidth(20);
      expect(screen.queryByRole("separator")).toBeNull();
      inWidth(90);
      expect(border().getAttribute("aria-valuenow")).toBe("60");
    }
    fireEvent.doubleClick(border());
    expect(border().getAttribute("aria-valuenow")).toBe("50");
    expect(moved()).toEqual({});
    expect(said).toEqual([]);
  });

  it("tells a plugin that keeps the sizes itself, and shows what it says then", () => {
    const { moved, said, session } = show(...two("row", 50), root("area"));
    vi.useFakeTimers();
    fireEvent.keyDown(border(), { key: "ArrowRight" });
    fireEvent.keyDown(border(), { key: "ArrowRight" });
    expect(border().getAttribute("aria-valuenow")).toBe("60");
    expect(said).toEqual([]);
    act(() => void vi.runAllTimers());
    vi.useRealTimers();
    expect(said).toMatchObject([{ type: "change", id: "border", value: 60 }]);
    expect(moved()).toEqual({});
    fireEvent.doubleClick(border());
    expect(said).toHaveLength(1);
    // Until it answers the border stays where the user left it, whatever else changes.
    act(
      () => void session.update({ version: 2, answers: 0, elements: [{ type: "text", id: "t", text: "t" }] }),
    );
    expect(border().getAttribute("aria-valuenow")).toBe("60");
    act(() => {
      const elements: ScreenElement[] = [{ type: "splitter", id: "border", value: 33 }];
      session.update({ version: 3, answers: 1, elements });
    });
    expect(border().getAttribute("aria-valuenow")).toBe("33");
  });

  it.each([
    ["a double click", () => void fireEvent.doubleClick(border())],
    ["Enter", () => void fireEvent.keyDown(border(), { key: "Enter" })],
  ])("puts a border that a plugin keeps back to its beginning with %s, once", (_, reset) => {
    const splitter = { type: "splitter", id: "border", value: 70, beginning: 40 } as const;
    const { said, moved } = show(...two("row", 70).slice(0, 3), splitter, root("area"));
    reset();
    reset();
    expect(border().getAttribute("aria-valuenow")).toBe("40");
    expect(said).toMatchObject([{ type: "change", id: "border", value: 40 }]);
    expect(moved()).toEqual({});
  });

  it("tells where keys put a border before what is done next, which may take the border away", () => {
    const go: ScreenElement = { type: "button", id: "go", label: "Other look" };
    const { said, update } = show(...two("row", 50), go, root("area", "go"));
    vi.useFakeTimers();
    fireEvent.keyDown(border(), { key: "ArrowRight" });
    fireEvent.keyDown(border(), { key: "ArrowRight" });
    fireEvent.click(screen.getByRole("button", { name: "Other look" }));
    expect(said).toMatchObject([
      { type: "change", id: "border", value: 60, seen: 1 },
      { type: "press", id: "go" },
    ]);
    update([{ type: "row", id: "area", children: ["a", "b"], shares: 1 }]);
    act(() => void vi.runAllTimers());
    vi.useRealTimers();
    expect(said).toHaveLength(2);
  });

  it("draws a small text without a space before it, with a sign of its tone or not", () => {
    show(
      { type: "bar", id: "bar", children: ["plain", "tone"] },
      { type: "line", id: "line", children: ["low"] },
      { type: "text", id: "plain", text: "2 of 4 read", style: "status" },
      { type: "text", id: "tone", text: "1 is late", style: "status", tone: "warning" },
      { type: "text", id: "low", text: "Nothing changed", style: "status" },
      root("bar", "line"),
    );
    const texts = screen.getAllByRole("status").map(({ textContent }) => textContent);
    expect(texts).toEqual(["2 of 4 read", "1 is late", "Nothing changed"]);
  });

  it("has the sign of a tone read out wherever a tone may stand", () => {
    const fact = { name: "Checksum", value: "differs", tone: "error" } as const;
    show(
      { type: "text", id: "title", text: "3 files are missing", style: "title", tone: "warning" },
      { type: "section", id: "section", title: "Last run", tone: "success", children: ["facts"] },
      { type: "facts", id: "facts", items: [fact, { name: "Size", value: "2 kB" }] },
      {
        ...{ type: "cards", id: "cards", label: "Found" },
        items: [{ key: "a", title: "Alien", badge: "In the file", badgeTone: "info" }],
      },
      root("title", "section", "cards"),
    );
    expect(screen.getByRole("heading", { name: /Warning\s*3 files are missing/ })).toBeTruthy();
    expect(screen.getByRole("heading", { name: /Success\s*Last run/ })).toBeTruthy();
    const values = screen.getAllByRole("definition");
    expect(values.map((value) => within(value).queryByRole("img")?.getAttribute("aria-label"))).toEqual([
      "Error",
      undefined,
    ]);
    expect(screen.getByRole("button", { name: /Alien.*Information\s*In the file/ })).toBeTruthy();
  });

  it("gives the tone of a bar and a line to their texts, one sign for all, and leaves a text its own", () => {
    show(
      { type: "bar", id: "bar", label: "State", children: ["state", "own"], tone: "warning" },
      { type: "line", id: "line", children: ["low"], tone: "quiet" },
      { type: "text", id: "state", text: "Read only" },
      { type: "text", id: "own", text: "Saved", tone: "success", strong: true, announce: true },
      { type: "text", id: "low", text: "Nothing changed" },
      root("bar", "line"),
    );
    const bar = screen.getByRole("group", { name: "State" });
    expect(
      within(bar)
        .getAllByRole("img")
        .map((sign) => sign.getAttribute("aria-label")),
    ).toEqual(["Warning", "Success"]);
    expect(within(bar).getByRole("status").textContent).toBe("Saved");
    expect(screen.getAllByRole("img")).toHaveLength(2);
  });

  it.each(["bar", "line"] as const)("draws a menu, a picture, a task and what came of it in a %s", (type) => {
    const { said, update } = show(
      { type: "image", id: "logo", picture: { from: "asset", path: "logo.svg" }, alt: "Logo", size: "large" },
      { type: "progress", id: "task", label: "Copying", done: 1, total: 2, cancellable: true },
      { type: "button", id: "again", label: "Again" },
      { type: "menu", id: "menu", label: "Copies", children: ["again"] },
      { type, id: "holder", children: ["logo", "task", "menu"] },
      root("holder"),
    );
    expect(screen.getByRole("img", { name: "Logo" })).toBeDefined();
    expect(screen.getByRole("progressbar", { name: "Copying" })).toBeDefined();
    const tools = within(screen.getByRole("group", { name: "Copies" }));
    fireEvent.click(tools.getByRole("button", { name: "Again" }));
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(said).toMatchObject([
      { type: "press", id: "again" },
      { type: "press", id: "task" },
    ]);
    update([{ type: "banner", id: "task", tone: "error", text: "Copying: the disk is full" }]);
    expect(screen.getByRole("alert").textContent).toBe("Copying: the disk is full");
    expect(within(screen.getByRole("alert")).getByRole("img", { name: "Error" })).toBeDefined();
    expect(screen.queryByRole("status")).toBeNull();
    update([{ type: "banner", id: "task", tone: "info", text: "Copying was cancelled" }]);
    expect(screen.getByRole("status").textContent).toBe("Copying was cancelled");
  });

  describe("every part that may stand somewhere is drawn there", () => {
    const options = [{ key: "a", label: "All" }];
    /** Parts of every kind that show something by themselves, all with the same word; a text and its place are drawn in `screen-text-view.test.tsx`. */
    const PARTS: {
      readonly [T in Exclude<
        ScreenElementType,
        "screen" | "separator" | "spacer" | "splitter" | "textView" | "textEdit" | "textPlace"
      >]: ScreenElementOf<T>;
    } = {
      text: { type: "text", id: "part", text: "Here", announce: true },
      banner: { type: "banner", id: "part", tone: "info", text: "Here" },
      facts: { type: "facts", id: "part", items: [{ name: "Here", value: "1979" }] },
      image: { type: "image", id: "part", picture: { from: "asset", path: "logo.svg" }, alt: "Here" },
      link: { type: "link", id: "part", label: "Here", url: "https://example.org" },
      button: { type: "button", id: "part", label: "Here" },
      textField: { type: "textField", id: "part", label: "Here", value: "" },
      checkbox: { type: "checkbox", id: "part", label: "Here", value: true },
      select: { type: "select", id: "part", label: "Here", value: "a", options },
      filter: { type: "filter", id: "part", label: "Here", value: "a", options },
      snippets: {
        type: "snippets",
        id: "part",
        label: "Here",
        items: [{ label: "Artist", text: "{artist}" }],
      },
      table: { type: "table", id: "part", label: "Here", columns: [{ key: "a", title: "A" }], rowCount: 0 },
      cards: { type: "cards", id: "part", label: "Here", items: [{ key: "a", title: "Alien" }] },
      progress: { type: "progress", id: "part", label: "Here" },
      row: { type: "row", id: "part", children: ["inner"] },
      column: { type: "column", id: "part", children: ["inner"] },
      bar: { type: "bar", id: "part", children: ["inner"] },
      line: { type: "line", id: "part", children: ["inner"] },
      menu: { type: "menu", id: "part", children: ["inner"] },
      panel: { type: "panel", id: "part", label: "Here", children: ["inner"] },
      section: { type: "section", id: "part", title: "Here", children: ["inner"] },
      details: { type: "details", id: "part", title: "Here", record: "a", open: true, children: ["inner"] },
      dialog: { type: "dialog", id: "part", title: "Here", children: ["inner"] },
      byRoom: { type: "byRoom", id: "part", wide: ["inner"], narrow: ["inner"] },
    };
    const inner: ScreenElement = { type: "button", id: "inner", label: "Here" };
    const ALL = Object.values(PARTS);
    const withOnly = (types: readonly string[]) => ALL.filter(({ type }) => types.includes(type));
    const HOLDERS: Readonly<Record<string, readonly [(children: string[]) => ScreenElement, typeof ALL]>> = {
      line: [(children) => ({ type: "line", id: "holder", children }), withOnly(SCREEN_LINE_PARTS)],
      bar: [(children) => ({ type: "bar", id: "holder", children }), withOnly(SCREEN_BAR_PARTS)],
      menu: [(children) => ({ type: "menu", id: "holder", children }), withOnly(SCREEN_MENU_PARTS)],
      row: [(children) => ({ type: "row", id: "holder", children }), ALL],
      column: [(children) => ({ type: "column", id: "holder", children }), ALL],
      panel: [(children) => ({ type: "panel", id: "holder", label: "Panel", children }), ALL],
      section: [(children) => ({ type: "section", id: "holder", title: "Section", children }), ALL],
      dialog: [(children) => ({ type: "dialog", id: "holder", title: "Dialog", children }), ALL],
      details: [
        (children) => ({
          type: "details",
          id: "holder",
          title: "Details",
          record: "b",
          open: true,
          children,
        }),
        ALL,
      ],
    };
    const cases = Object.entries(HOLDERS).flatMap(([holder, [around, parts]]) =>
      parts.map((part) => ({ holder, part, type: part.type, around })),
    );
    /** What the parts are to a screen reader. `hidden`: details that a dialog holds lie over the screen, under that dialog. */
    const NAMED = [
      "button",
      "checkbox",
      "combobox",
      "grid",
      "radiogroup",
      "group",
      "img",
      "link",
      "list",
      "progressbar",
      "region",
      "table",
      "textbox",
    ];
    it.each(cases)("a $type in a $holder", ({ around, part }) => {
      show(inner, part, around(["part"]), root("holder"));
      const isHere = ({ textContent }: HTMLElement) => textContent?.includes("Here") === true;
      const found = [
        ...NAMED.flatMap((role) => screen.queryAllByRole(role, { name: "Here", hidden: true })),
        ...["status", "term"].flatMap((role) => screen.queryAllByRole(role).filter(isHere)),
      ];
      expect(found).not.toEqual([]);
    });
  });

  it("draws a title in a line as heavy as in 0.7.0, whichever word says it", () => {
    show(
      { type: "line", id: "line", children: ["title", "strong", "plain"] },
      { type: "text", id: "title", text: "Books", style: "title", announce: true },
      { type: "text", id: "strong", text: "Three", strong: true, announce: true },
      { type: "text", id: "plain", text: "read", announce: true },
      root("line"),
    );
    const isHeavy = screen
      .getAllByRole("status")
      .map(({ textContent, classList }) => [textContent, classList.contains("font-semibold")]);
    expect(isHeavy).toEqual([
      ["Books", true],
      ["Three", true],
      ["read", false],
    ]);
  });

  it("puts the focus into a field of a dialog that is written in a column", () => {
    const { session } = show(
      { type: "column", id: "column", children: ["ask", "Name"] },
      { type: "dialog", id: "ask", title: "Who?", children: ["Person"] },
      { ...field("Person"), key: "name" } as ScreenElement,
      field("Name"),
      root("column"),
    );
    act(() => void session.focus("name"));
    expect(
      within(screen.getByRole("dialog", { name: "Who?" }))
        .getByRole("textbox")
        .matches(":focus"),
    ).toBe(true);
  });

  it("shows the keys of a shortcut in a menu and behind its dots", () => {
    show(
      { type: "menu", id: "bar", children: ["wrap", "next"] },
      { type: "checkbox", id: "wrap", label: "Wrap", value: false, show: "always", shortcut: "wrap" },
      { type: "button", id: "next", label: "Next", show: "never", shortcut: "next" },
      root("bar"),
    );
    const wrap = screen.getByRole("button", { name: "Wrap" });
    expect([wrap.title, wrap.getAttribute("aria-keyshortcuts")]).toEqual(["Wrap (Alt+Z)", "Alt+Z"]);
    fireEvent.click(screen.getByRole("button", { name: "More" }));
    expect(screen.getByRole("menuitem", { name: "Next" }).getAttribute("aria-keyshortcuts")).toBe("N");
  });

  it("shows an icon alone in a menu, and with its label in a bar and behind the dots", () => {
    const find: ScreenElement = { type: "button", id: "find", label: "Find", icon: "search", open: true };
    show(
      { type: "bar", id: "bar", children: ["again", "menu"] },
      { type: "menu", id: "menu", children: ["find", "wrap", "line", "copy", "tea"] },
      find,
      { ...find, id: "again", label: "Find again", open: false },
      { type: "checkbox", id: "wrap", label: "Wrap", value: true, show: "never" },
      { type: "separator", id: "line" },
      { type: "button", id: "copy", label: "Copy", icon: "copy", show: "never" },
      {
        ...{ type: "select", id: "tea", label: "Tea", value: "g", show: "never" },
        options: [
          { key: "g", label: "Green" },
          { key: "b", label: "Black" },
        ],
      },
      root("bar"),
    );
    const find1 = screen.getByRole("button", { name: "Find", expanded: true });
    expect([find1.textContent, find1.title]).toEqual(["", "Find"]);
    expect(screen.getByRole("button", { name: "Find again", expanded: false }).textContent).toBe(
      "Find again",
    );
    fireEvent.click(screen.getByRole("button", { name: "More" }));
    expect(screen.getByRole("menuitemcheckbox", { name: "Wrap" }).getAttribute("aria-checked")).toBe("true");
    expect(screen.getByRole("menuitem", { name: "Copy" })).toBeTruthy();
    expect(screen.getAllByRole("separator")).toHaveLength(1);
    expect(screen.getByRole("menuitem", { name: "Tea" }).getAttribute("aria-description")).toBe("Green");
  });

  it("shows an icon alone at the title of details and of a section, and a label where there is no icon", () => {
    const next: ScreenElement = { type: "button", id: "next", label: "Next", icon: "next", error: "no" };
    show(
      { type: "row", id: "row", children: ["about"] },
      {
        ...{ type: "details", id: "about", record: "a", title: "Alien", open: true },
        ...{ actions: ["next", "lend"], children: ["parts"] },
      },
      next,
      { type: "button", id: "lend", label: "Lend" },
      { type: "section", id: "parts", title: "Parts", actions: ["add"], children: [] },
      { type: "button", id: "add", label: "Add", icon: "add" },
      root("row"),
    );
    const seen = (name: string) => screen.getByRole("button", { name }).textContent;
    expect([seen("Next"), seen("Lend"), seen("Add")]).toEqual(["", "Lend", ""]);
    expect(screen.getByRole("alert").textContent).toContain("no");
  });

  it("names a check box that is an icon alone, with a mouse and with a finger", () => {
    vi.useFakeTimers();
    onTestFinished(() => void vi.useRealTimers());
    show(
      { type: "menu", id: "menu", children: ["all"] },
      { type: "checkbox", id: "all", label: "Hidden", info: "Files too", icon: "info", value: false },
      root("menu"),
    );
    const all = screen.getByRole("button", { name: "Hidden", pressed: false });
    expect([all.title, all.textContent]).toEqual(["Hidden: Files too", ""]);
    fireEvent.pointerDown(all, { pointerType: "touch" });
    act(() => void vi.advanceTimersByTime(500));
    expect(all.textContent).toBe("Hidden");
  });

  it("says below a bar what is wrong in it", () => {
    const wrong = { ...field("Year"), info: "Of the first print", error: "Not a year" } as ScreenElement;
    show(
      { type: "bar", id: "bar", children: ["Year", "go", "on"] },
      wrong,
      { type: "button", id: "go", label: "Go", error: "No room" },
      { type: "checkbox", id: "on", label: "Wrap", value: true, show: "always" },
      root("bar"),
    );
    const texts = screen.getAllByRole("alert").map(({ textContent }) => textContent);
    expect(texts).toEqual(["Year: Not a year", "Go: It did not work: No room"]);
    expect(
      screen.getByRole("textbox", { name: "Year", description: /Not a year/ }).getAttribute("aria-invalid"),
    ).toBe("true");
    expect(screen.getByRole("button", { name: "Wrap" }).getAttribute("aria-pressed")).toBe("true");
  });

  it("ends alone when it cannot be drawn", () => {
    const quiet = vi.spyOn(console, "error").mockImplementation(() => undefined);
    const broken = { type: "facts", id: "facts" } as unknown as ScreenElement;
    const { notDrawn } = show(broken, root("facts"));
    expect(notDrawn).toHaveBeenCalledOnce();
    quiet.mockRestore();
  });
});
