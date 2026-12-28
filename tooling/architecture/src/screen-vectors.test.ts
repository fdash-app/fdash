import { readdirSync, readFileSync } from "node:fs";
import {
  type ScreenColumn,
  type ScreenElement,
  type ScreenMessage,
  type ScreenUpdate,
  ScreenUpdateSchema,
} from "@fdash-app/contracts";
import {
  afterEdit,
  arranged,
  buildKeymap,
  buttonOfEnter,
  cellKey,
  type DraftValue,
  detailsBorder,
  fitting,
  footerParts,
  frontOf,
  type InputMode,
  isCovered,
  pastedCells,
  rowClick,
  type ScreenCellPlace,
  ScreenSession,
  type ShortcutAct,
  shortcutAct,
  shortcutId,
  shortcutOf,
  shortcutOfEnter,
  standing,
  TableHands,
  type TablePress,
  type TableShape,
  type TypedAt,
  tableRoom,
  tableStep,
  type UserAction,
} from "@fdash-app/web-core";
import { describe, expect, test } from "vitest";

/** Sessions every user interface has to pass, whatever language it is written in (docs/architecture/described-screens.md). */
interface Step {
  readonly what: string;
  readonly update?: ScreenUpdate;
  readonly user?:
    | { readonly do: "change"; readonly id: string; readonly value: DraftValue; readonly at?: TypedAt }
    | { readonly do: "edit"; readonly cell: ScreenCellPlace; readonly value: string }
    | { readonly do: "act"; readonly action: UserAction }
    | { readonly do: "cursorTo"; readonly table: string; readonly at: number }
    | { readonly do: "showRows"; readonly table: string; readonly first: number; readonly end: number }
    | { readonly do: "repeat" }
    | { readonly do: "fold"; readonly section: string; readonly isFolded: boolean }
    /** The plugin asks for it (`focus`), and it is given at once with `isGiven`. */
    | { readonly do: "focus"; readonly key: string; readonly isGiven?: true }
    /** The user goes into a text field by its shortcut. */
    | { readonly do: "goTo"; readonly field: string }
    /** The user goes into a text field by themselves. */
    | { readonly do: "enter" }
    /** In the table `table`, through its `TableHands`. */
    | { readonly do: "key"; readonly table: string; readonly press: TablePress }
    | { readonly do: "typeInCell"; readonly table: string; readonly value: string }
    | { readonly do: "endEdit"; readonly table: string; readonly how: Parameters<typeof afterEdit>[0] }
    | { readonly do: "paste"; readonly table: string; readonly text: string };
  /** Why the update cannot be drawn. */
  readonly wrong?: string;
  /** What fdash tells above the screen. */
  readonly notices?: readonly unknown[];
  /** The dialog in front, and those that nobody asked for. */
  readonly dialog?: string | null;
  readonly unasked?: readonly string[];
  /** The cell that is edited, by its table. */
  readonly editor?: Readonly<Record<string, object | null>>;
  /** The messages it leads to. */
  readonly says?: readonly ScreenMessage[];
  /** The values that stand in fields. */
  readonly shows?: Readonly<Record<string, DraftValue>>;
  readonly problems?: Readonly<Record<string, unknown>>;
  readonly cells?: readonly (readonly [ScreenCellPlace, string])[];
  readonly cursor?: Readonly<Record<string, unknown>>;
  /** The first known row of a table and the one after the last. */
  readonly known?: Readonly<Record<string, readonly [number, number]>>;
  /** What is missing of `top`, `bottom` and `covering` is empty. */
  readonly arranged?: object;
  readonly enter?: Readonly<Record<string, string | null>>;
  /** By the width of the tab in rem; `enter`, `numbered` and the main button of `arranged` are those of a wide one. */
  readonly keysIn?: Readonly<
    Record<
      string,
      {
        readonly enter?: Readonly<Record<string, string | null>>;
        readonly primary?: string | null;
        readonly numbered?: string | null;
      }
    >
  >;
  /** By the width of the tab in rem. */
  readonly covered?: Readonly<Record<string, boolean>>;
  readonly footer?: Readonly<Record<string, { id: string; texts: string[]; buttons: string[] }>>;
  /** The cards that digits choose from. */
  readonly numbered?: string | null;
  /** What the keys of a shortcut do; `null`: they are not the screen's. */
  readonly shortcuts?: Readonly<Record<string, ShortcutAct | null>>;
  /** The same by the width of the tab in rem; `shortcuts` are those of a wide one. */
  readonly shortcutsIn?: Readonly<Record<string, Readonly<Record<string, ShortcutAct | null>>>>;
  /** The field that gets the focus; asked with `do: "focus"`, which finds `null` when there is none. */
  readonly focus?: string | null;
  readonly folded?: Readonly<Record<string, boolean>>;
}

const FOLDER = new URL("../../../packages/contracts/screens/user-interface/", import.meta.url);

describe.each(readdirSync(FOLDER))("%s", (file) => {
  const { steps } = JSON.parse(readFileSync(new URL(file, FOLDER), "utf8")) as { steps: Step[] };
  test("goes as written", () => {
    let said: ScreenMessage[] = [];
    let n = 0;
    const session = new ScreenSession(
      (message) => {
        n += 1;
        said.push({ ...message, n });
        return n;
      },
      () => undefined,
    );
    const room = { isNarrow: false, away: new Map() };
    const hands = new Map<string, TableHands>();
    const handsOn = (table: string) => {
      const around = () => ({
        ...{ view: session.view, session, typing: session, room, input: "fine" as const },
        act: (action: UserAction) => session.act(action),
      });
      const known = hands.get(table) ?? new TableHands(table, around, () => undefined);
      hands.set(table, known);
      return known;
    };
    for (const step of steps) {
      said = [];
      if (step.update !== undefined) {
        const taken = session.update(ScreenUpdateSchema.parse(step.update));
        expect(taken.ok ? undefined : taken.problem, step.what).toBe(step.wrong);
        for (const each of hands.values()) each.rowsChanged();
      }
      if (step.user !== undefined) act(session, handsOn, step.user);
      check(step, session, said);
      for (const [table, editor] of Object.entries(step.editor ?? {})) {
        const now = handsOn(table).editor;
        if (editor === null) expect(now, step.what).toBeUndefined();
        else expect(now, step.what).toMatchObject(editor);
      }
    }
  });
});

function act(
  session: ScreenSession,
  handsOn: (table: string) => TableHands,
  user: NonNullable<Step["user"]>,
): void {
  if (user.do === "repeat") session.repeat();
  else if (user.do === "fold") session.fold(user.section, user.isFolded);
  else if (user.do === "focus") {
    session.focus(user.key);
    if (user.isGiven === true) session.askedFocus.take(session.askedFocus.field ?? "");
  } else if (user.do === "goTo") session.goTo(user.field);
  else if (user.do === "enter") session.askedFocus.entered();
  else if (user.do === "key") handsOn(user.table).key(user.press, 10);
  else if (user.do === "typeInCell") handsOn(user.table).type(user.value);
  else if (user.do === "endEdit") handsOn(user.table).endEdit(user.how);
  else if (user.do === "paste") handsOn(user.table).paste(user.text);
  else if (user.do === "change") session.change(user.id, user.value, user.at);
  else if (user.do === "edit") session.edit(user.cell, user.value);
  else if (user.do === "act") session.act(user.action);
  else if (user.do === "cursorTo") session.cursorTo(user.table, user.at);
  else session.showRows(user.table, user.first, user.end);
}

const WIDE = "80";
/** The unit in rem, that of a mouse. */
const UNIT = 1.375;

function check(step: Step, { view, askedFocus }: ScreenSession, said: readonly ScreenMessage[]): void {
  const { what } = step;
  const { screen, drafts, tables } = view;
  const at = (width: string) => {
    const stands = standing(screen, { rem: Number(width), unit: UNIT }).screen;
    return { stands, front: frontOf(stands, { widthInRem: Number(width), folded: view.folded }) };
  };
  if (step.says !== undefined) expect(said, what).toEqual(step.says);
  for (const [id, value] of Object.entries(step.shows ?? {})) {
    const element = screen.elements.get(id);
    const own = element !== undefined && "value" in element ? element.value : undefined;
    expect(drafts.get(id)?.value ?? own, what).toBe(value);
  }
  if (step.problems !== undefined) {
    const problems = [...drafts].flatMap(([id, { problem }]) =>
      problem === undefined ? [] : [[id, problem]],
    );
    expect(Object.fromEntries(problems), what).toEqual(step.problems);
  }
  if (step.cells !== undefined) {
    const expected = step.cells.map(([cell, text]) => [cellKey(cell), text]);
    expect(
      [...drafts].map(([key, { value }]) => [key, value]),
      what,
    ).toEqual(expected);
  }
  for (const [id, cursor] of Object.entries(step.cursor ?? {}))
    expect(tables.get(id)?.cursor, what).toEqual(cursor);
  for (const [id, [from, end]] of Object.entries(step.known ?? {})) {
    const places = [...(screen.rows.get(id)?.keys() ?? [])].sort((a, b) => a - b);
    expect([places.length, places[0], (places.at(-1) ?? 0) + 1], what).toEqual([end - from, from, end]);
  }
  if (step.notices !== undefined) expect(view.notices, what).toEqual(step.notices);
  if (step.dialog !== undefined) expect(arranged(screen).dialog ?? null, what).toBe(step.dialog);
  if (step.unasked !== undefined) expect([...view.unasked], what).toEqual(step.unasked);
  if (step.arranged !== undefined)
    expect({ ...arranged(screen), primary: at(WIDE).front.primary }, what).toEqual({
      top: [],
      bottom: [],
      covering: [],
      ...step.arranged,
    });
  const { enter, numbered, keysIn = {} } = step;
  for (const [width, keys] of [[WIDE, { enter, numbered }] as const, ...Object.entries(keysIn)]) {
    const { stands, front } = at(width);
    for (const [id, button] of Object.entries(keys.enter ?? {}))
      expect(buttonOfEnter(stands, id, front) ?? null, `${what}: Enter at ${width}`).toBe(button);
    if (keys.numbered !== undefined) expect(front.numbered ?? null, what).toBe(keys.numbered);
    if ("primary" in keys) expect(front.primary ?? null, `${what}: main at ${width}`).toBe(keys.primary);
  }
  for (const [width, covered] of Object.entries(step.covered ?? {}))
    expect(isCovered(at(width).stands, Number(width)), `${what}: covered at ${width}`).toBe(covered);
  for (const [width, { id, ...parts }] of Object.entries(step.footer ?? {}))
    expect(footerParts(screen, id, Number(width)), what).toMatchObject(parts);
  for (const [width, shortcuts] of Object.entries({ [WIDE]: step.shortcuts ?? {}, ...step.shortcutsIn }))
    for (const [name, does] of Object.entries(shortcuts)) {
      const { stands, front } = at(width);
      const place = { screen: stands, front, screenId: "", keymap: buildKeymap({}) };
      expect(shortcutAct(place, name) ?? null, `${what}: ${name} at ${width}`).toEqual(does);
    }
  if (step.focus !== undefined) expect(askedFocus.field ?? null, what).toBe(step.focus);
  if (step.folded !== undefined) expect(Object.fromEntries(view.folded), what).toEqual(step.folded);
}

/** Decisions that need no session: a question and its answer (docs/architecture/described-screens.md). */
const decisions = <T>(file: string): T =>
  JSON.parse(
    readFileSync(new URL(`../../../packages/contracts/screens/decisions/${file}`, import.meta.url), "utf8"),
  ) as T;

describe("what keys and clicks do", () => {
  const keys = decisions<{
    base: TableShape;
    cases: { what: string; press: TablePress; shape?: Partial<TableShape>; step: unknown }[];
  }>("table-keys.json");
  test.each(keys.cases)("$what", ({ press, shape, step }) => {
    const whole = { ...keys.base, ...shape };
    expect(tableStep(press, { ...whole, row: whole.row ?? undefined }) ?? null).toEqual(step);
  });

  test("where the cursor stands after an edit", () => {
    type Place = [number, number];
    const { rowCount, columns, cases } = decisions<
      Pick<TableShape, "rowCount" | "columns"> & {
        cases: { how: Parameters<typeof afterEdit>[0]; from: Place; to: Place }[];
      }
    >("after-edit.json");
    for (const { how, from, to } of cases) {
      const shape = {
        rowCount,
        columns,
        pageRows: 1,
        row: undefined,
        selectsRows: false,
        hasSelected: false,
      };
      const place = afterEdit(how, { ...shape, cursor: { at: from[0], column: from[1] } });
      expect([place.at, place.column], `${how} from ${from}`).toEqual(to);
    }
  });

  test("a click on a row", () => {
    const { cases } = decisions<{
      cases: { input: InputMode; keys: { ctrl: boolean; shift: boolean }; click: string }[];
    }>("clicks.json");
    for (const { input, keys: held, click } of cases) expect(rowClick(input, held)).toBe(click);
  });

  test("shortcuts of a screen", () => {
    type Press = {
      code: string;
      key: string;
      ctrl?: boolean;
      alt?: boolean;
      shift?: boolean;
      meta?: boolean;
    };
    const NOTHING = { version: 0, elements: new Map<string, ScreenElement>(), rows: new Map() };
    const NO_FRONT = frontOf(NOTHING, { widthInRem: 80, folded: new Map() });
    const { keys, cases, enter } = decisions<{
      keys: Record<string, string[]>;
      enter: {
        keys: Record<string, string[]>;
        has: string[];
        cases: { what: string; press: Press; lines?: "several"; submits?: false; shortcut: string | null }[];
      };
      cases: { what: string; press: Press; typing: boolean; shortcut: string | null }[];
    }>("shortcuts.json");
    const keymapOf = (all: Record<string, string[]>) =>
      buildKeymap(
        Object.fromEntries(
          Object.entries(all).map(([name, chords]) => [shortcutId("shelf.books", name), chords]),
        ),
      );
    const keymap = keymapOf(keys);
    const inputOf = ({ code, key, ctrl = false, alt = false, shift = false, meta = false }: Press) => ({
      code,
      key,
      ctrlKey: ctrl,
      altKey: alt,
      shiftKey: shift,
      metaKey: meta,
    });
    for (const { what, press, typing, shortcut } of cases) {
      const input = inputOf(press);
      const place = { screen: NOTHING, front: NO_FRONT, screenId: "shelf.books", keymap };
      expect(shortcutOf(input, typing, place) ?? null, what).toBe(shortcut);
      expect(shortcutOf(input, typing, { ...place, screenId: "shelf.other" }), what).not.toBe("find");
    }
    const root: ScreenElement = { type: "screen", id: "root", children: [], shortcuts: enter.has };
    const screen = { ...NOTHING, elements: new Map([["root", root]]) };
    const place = { screen, front: NO_FRONT, screenId: "shelf.books", keymap: keymapOf(enter.keys) };
    for (const { what, press, lines, submits = true, shortcut } of enter.cases) {
      const field = {
        ...(lines && { multiline: true as const }),
        ...(submits && { submits: true as const }),
      };
      expect(shortcutOfEnter(inputOf(press), field, place) ?? null, what).toBe(shortcut);
    }
  });
});

test("what is pasted", () => {
  const { cases } = decisions<{
    cases: { what: string; text: string; column: number; selected?: boolean; paste: object | null }[];
  }>("pasted.json");
  const columns = ["a", "b", "c"].map((key) => ({ key }));
  for (const { what, text, column, selected = false, paste } of cases)
    expect(pastedCells(text, { key: "r", cells: [], selected }, columns, column) ?? null, what).toEqual(
      paste && { type: "paste", row: "r", ...paste },
    );
});

test("which buttons stand in a bar", () => {
  const { gap, menu, cases } = decisions<{
    gap: number;
    menu: number;
    cases: {
      what: string;
      widths: number[];
      leaves: ("first" | "later" | "last" | null)[];
      room: number;
      hasMenu?: boolean;
      shown: number[];
    }[];
  }>("fitting.json");
  for (const { what, widths, leaves, room, hasMenu = false, shown } of cases) {
    const parts = widths.map((width, at) => ({ width, leaves: leaves[at] ?? undefined }));
    expect([...fitting(parts, { room, gap, menu, hasMenu })], what).toEqual(shown);
  }
});

describe("the columns of a table", () => {
  const NOTHING = { ticks: false, actions: false, pictures: false };
  const { columns, cases } = decisions<{
    columns: ScreenColumn[];
    cases: { what: string; width: number; away: Record<string, string> }[];
  }>("columns.json");

  test.each(cases)("$what", ({ width, away }) => {
    expect(Object.fromEntries(tableRoom(columns, width, NOTHING).away)).toEqual(away);
  });

  test("each has its least width from 320 to 1,600 px, and none comes back with less room", () => {
    const ALL = { ticks: true, actions: true, pictures: true };
    let before = 0;
    for (let px = 320; px <= 1_600; px += 10) {
      const { least, away } = tableRoom(columns, px / 16, ALL);
      const sum = [...least.values()].reduce((total, one) => total + one, 0);
      expect(least.size + away.size).toBe(columns.length);
      expect(least.has("artist")).toBe(true);
      if (least.size > 1) expect(sum, `${px} px`).toBeLessThanOrEqual(px / 16 - 11.75);
      expect(least.size, `${px} px`).toBeGreaterThanOrEqual(before);
      before = least.size;
    }
    expect(before).toBe(columns.length);
  });
});

describe("how a screen stands in its room", () => {
  const { cases } = decisions<{
    cases: {
      what: string;
      elements: ScreenElement[];
      width: number;
      moved?: number;
      /** Where the user put the splitters. */
      borders?: Record<string, number>;
      rows: Record<string, { widths: Record<string, number>; borders?: unknown[] }>;
      children?: Record<string, string[]>;
      types?: Record<string, string>;
      covering?: string[];
    }[];
  }>("standing.json");
  const rounded = (number: number) => Math.round(number * 10) / 10;
  test.each(cases)(
    "$what",
    ({ elements, width, moved, borders, rows, children = {}, types = {}, covering }) => {
      const described = {
        version: 1,
        elements: new Map(elements.map((one) => [one.id, one])),
        rows: new Map(),
      };
      const stands = standing(described, {
        rem: width,
        unit: 1,
        moved,
        ...(borders === undefined ? {} : { borders }),
      });
      const drawn = [...stands.rows].map(([id, { parts, sizes, borders: movable }]) => {
        const widths = Object.fromEntries(parts.map((part) => [part.id, rounded(sizes.get(part.id) ?? 0)]));
        const all = movable.map(({ id: name, at, ratio, min, max }) => ({
          id: name,
          at,
          ratio: rounded(ratio),
          min: rounded(min),
          max: rounded(max),
        }));
        return [id, { widths, ...(all.length === 0 ? {} : { borders: all }) }];
      });
      expect(Object.fromEntries(drawn)).toEqual(rows);
      for (const [id, inside] of Object.entries(children))
        expect(stands.screen.elements.get(id), id).toMatchObject({ children: inside });
      for (const [id, type] of Object.entries(types))
        expect(stands.screen.elements.get(id)?.type, id).toBe(type);
      if (covering !== undefined) expect(arranged(stands.screen).covering).toEqual(covering);
    },
  );
});

test("where the border to the details stands", () => {
  const { cases } = decisions<{
    cases: {
      what: string;
      width: number;
      share?: "less" | "more";
      moved?: number;
      ratio: number;
      min: number;
      max: number;
    }[];
  }>("border.json");
  const rounded = (percent: number) => Math.round(percent * 10) / 10;
  for (const { what, width, share, moved, ...expected } of cases) {
    const { ratio, min, max } = detailsBorder(width, share, moved);
    expect({ ratio: rounded(ratio), min: rounded(min), max: rounded(max) }, what).toEqual(expected);
  }
});
