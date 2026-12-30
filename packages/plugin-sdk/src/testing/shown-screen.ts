import {
  OWN_SHORTCUTS,
  SCREEN_LIMITS,
  SCREEN_ROOT,
  type ScreenElement,
  type ScreenElementOf,
  type ScreenKeyAct,
  type ScreenRow,
  type ScreenUpdate,
} from "@fdash-app/contracts";
import type { Said } from "./test-session.ts";

/** Which arrangement of a `ui.byRoom` is there. */
export type TestRoom = "wide" | "narrow";

type Key = string | number;
type Field = ScreenElementOf<"textField" | "checkbox" | "select" | "filter">;
const FIELDS: ReadonlySet<string> = new Set(["textField", "checkbox", "select", "filter"]);

/** What the user sees after some updates, found by its labels. */
export class ShownScreen {
  readonly #elements = new Map<string, ScreenElement>();
  readonly #rows = new Map<string, Map<number, ScreenRow>>();
  /** From the top down. */
  readonly #inOrder: readonly ScreenElement[];
  readonly #room: TestRoom;

  constructor(updates: readonly ScreenUpdate[], room: TestRoom = "wide") {
    for (const { whole, elements = [], removed = [], rows = [] } of updates) {
      if (whole) this.#elements.clear();
      for (const element of elements) this.#elements.set(element.id, element);
      for (const id of removed) this.#elements.delete(id);
      for (const { table, from, rows: some } of rows) {
        const known = this.#rows.get(table) ?? new Map<number, ScreenRow>();
        for (const [at, row] of some.entries()) known.set(from + at, row);
        this.#rows.set(table, known);
      }
    }
    this.#room = room;
    this.#inOrder = this.#below(SCREEN_ROOT);
  }

  #below(id: string): readonly ScreenElement[] {
    const element = this.#elements.get(id);
    if (element === undefined) return [];
    if (element.type === "byRoom") return element[this.#room].flatMap((one) => this.#below(one));
    return [element, ...idsIn(element).flatMap((one) => this.#below(one))];
  }

  texts(): string[] {
    return this.#inOrder.flatMap((element) => {
      const rows = element.type === "table" ? this.#rowsIn(element).flatMap(({ cells }) => cells) : [];
      const texts = [...textsOf(element), ...rows.flatMap((cell) => textsOf(cell))];
      return texts.filter((text) => text !== "");
    });
  }

  element<T extends ScreenElement["type"]>(type: T, label?: string): ScreenElementOf<T> {
    const found = this.#inOrder.filter(
      (one): one is ScreenElementOf<T> => one.type === type && (label === undefined || nameOf(one) === label),
    );
    return this.#only(
      found,
      label === undefined ? `a ${type}` : `a ${type} '${label}'`,
      (one) => one.type === type,
    );
  }

  field(label: string): Field {
    const isField = (one: ScreenElement): one is Field => FIELDS.has(one.type);
    const found = this.#inOrder.filter(isField).filter((one) => nameOf(one) === label);
    const field = this.#only(found, `a field '${label}'`, isField);
    if (field.disabled === true) throw new Error(`The field '${label}' is disabled`);
    return field;
  }

  press(label: string, row?: Key, table?: string): Said {
    if (row === undefined) {
      const button = this.element("button", label);
      if (button.disabled === true) throw new Error(`The button '${label}' is disabled`);
      return { type: "press", id: button.id };
    }
    const place = this.row(row, table);
    const { actions = [] } = place.described;
    const action = actions.find((one) => one.label === label);
    if (action === undefined)
      throw new Error(
        `The row '${row}' has no button '${label}', but ${list(actions.map((one) => one.label))}`,
      );
    if (action.disabled === true) throw new Error(`The button '${label}' of the row '${row}' is disabled`);
    return { type: "press", id: place.id, row: place.row, action: action.id };
  }

  /** What fdash itself does with a text at a press or an Enter, of which the screen hears nothing. */
  actAt(said: Said): ScreenKeyAct | undefined {
    if ((said.type !== "press" && said.type !== "submit") || ("row" in said && said.row !== undefined))
      return undefined;
    const element = this.#elements.get(said.id);
    return element !== undefined && "act" in element ? element.act : undefined;
  }

  /**
   * What the keys of a shortcut do now: what an element with its name does, else what the screen does itself. `undefined`: they put the
   * focus into a field or open a link, of which the plugin hears nothing.
   */
  shortcut(name: string): Said | undefined {
    const { dialog, inFront, element } = this.#withShortcut(name);
    if (element?.type === "button" && element.busy !== true) return this.press(element.label);
    if (element?.type === "checkbox" && element.disabled !== true)
      return { type: "change", id: element.id, value: !element.value };
    if (element?.type === "link") return undefined;
    if (element !== undefined && FIELDS.has(element.type) && !isOff(element)) return undefined;
    if (element !== undefined) throw new Error(`The shortcut '${name}' does nothing now`);
    if (dialog === undefined && this.#ownShortcuts.includes(name))
      return { type: "shortcut", id: SCREEN_ROOT, name };
    const there = [...inFront.map(shortcutOf), ...(dialog === undefined ? this.#ownShortcuts : [])];
    const names = there.filter((one) => one !== undefined);
    throw new Error(`The screen has no shortcut '${name}', but ${list(names)}`);
  }

  /** What the keys do when they are held and said again; `undefined`: nothing. */
  heldShortcut(name: string): Said | undefined {
    const { dialog, element } = this.#withShortcut(name);
    if (element?.type === "button" && element.repeats === true) {
      const isOff = element.disabled === true || element.busy === true;
      return isOff ? undefined : { type: "press", id: element.id, held: true };
    }
    const root = this.#elements.get(SCREEN_ROOT);
    const isOwn = element === undefined && dialog === undefined && root?.type === "screen";
    return isOwn && root.repeats?.includes(name) === true
      ? { type: "shortcut", id: SCREEN_ROOT, name, held: true }
      : undefined;
  }

  /** What Enter in a field does when it is held and said again; `undefined`: nothing. */
  heldSubmit(label: string): Said | undefined {
    const field = this.#inOrder.find((one) => one.type === "textField" && one.label === label);
    const isAgain = field?.type === "textField" && field.repeats === true && field.disabled !== true;
    return isAgain ? { type: "submit", id: field.id, held: true } : undefined;
  }

  /** The open dialog, and what stands in front: without one that is everything. */
  get #front() {
    const dialog = this.#inOrder.findLast(({ type }) => type === "dialog");
    return { dialog, inFront: dialog === undefined ? this.#inOrder : this.#below(dialog.id) };
  }

  /** The open dialog, what stands in front, and what there has the shortcut. */
  #withShortcut(name: string) {
    const { dialog, inFront } = this.#front;
    const own = inFront.filter((one) => shortcutOf(one) === name);
    // A button whose part is open steps back for what is in it.
    const closed = own.find((one) => one.type !== "button" || one.open !== true);
    return { dialog, inFront, element: closed ?? own[0] };
  }

  /** Names that are used but not in the manifest, so they have no keys. */
  unknownShortcuts(declared: readonly string[]): readonly string[] {
    const known: readonly (string | undefined)[] = [undefined, ...OWN_SHORTCUTS, ...declared];
    const used = [...[...this.#elements.values()].map(shortcutOf), ...this.#ownShortcuts];
    return used.filter((name) => name !== undefined).filter((name) => !known.includes(name));
  }

  /** Throws when `focus` finds no field or text with the key: in the open dialog, if there is one. */
  focus(key: string): void {
    const canHave = (one: ScreenElement) => isText(one) || FIELDS.has(one.type);
    const { inFront } = this.#front;
    const found = inFront.some((one) => canHave(one) && fieldKey(one) === key && !isOff(one));
    if (!found)
      throw new Error(
        `The screen has no field or text with the key '${key}', but ${list(inFront.flatMap((one) => (canHave(one) ? (fieldKey(one) ?? []) : [])))}`,
      );
  }

  get #ownShortcuts(): readonly string[] {
    const root = this.#elements.get(SCREEN_ROOT);
    return root?.type === "screen" ? (root.shortcuts ?? []) : [];
  }

  edit(row: Key, column: string, value: string, table?: string): Said {
    const { id, row: key, described } = this.row(row, table);
    const { columns } = this.#table(table);
    const at = columns.findIndex((one) => one.key === column || one.title === column);
    const cell = described.cells[at];
    if (columns[at]?.editable !== true || (typeof cell === "object" && cell.readOnly === true))
      throw new Error(`The cell '${column}' of the row '${row}' cannot be edited`);
    return { type: "edit", id, row: key, column: columns[at].key, value };
  }

  /** A row, or a card. */
  open(row: Key, table?: string): Said {
    const card = this.#inOrder.find(
      (one) => one.type === "cards" && one.items.some(({ key }) => key === String(row)),
    );
    if (card !== undefined && table === undefined) return { type: "open", id: card.id, row: String(row) };
    const { id, row: key, described } = this.row(row, table);
    if (described.opens !== true) throw new Error(`The row '${row}' does not open`);
    return { type: "open", id, row: key };
  }

  rowsOf(label?: string): readonly ScreenRow[] {
    return this.#rowsIn(this.#table(label));
  }

  row(key: Key, table?: string) {
    const element = this.#table(table);
    const rows = this.#rowsIn(element);
    const described = rows.find((one) => one.key === String(key));
    if (described === undefined)
      throw new Error(
        `The table '${element.label}' has no row '${key}', but ${list(rows.map((one) => one.key))}`,
      );
    return { id: element.id, row: described.key, described };
  }

  /** The border whose place the plugin keeps. */
  splitter(label?: string): string {
    const isKept = (one: ScreenElement) => one.type === "splitter" && one.value !== undefined;
    const found = this.#inOrder.filter(
      (one) => isKept(one) && (label === undefined || nameOf(one) === label),
    );
    const what =
      label === undefined ? "a splitter with `onChange`" : `a splitter '${label}' with \`onChange\``;
    return this.#only(found, what, isKept).id;
  }

  /** What `dismiss` closes: what has this name, else what is in front. */
  inFront(name?: string): string {
    const open = this.#inOrder.filter(({ type }) => ["dialog", "details", "panel"].includes(type));
    if (name !== undefined)
      return this.#only(
        open.filter((one) => nameOf(one) === name),
        `'${name}' to close`,
        (one) => open.includes(one),
      ).id;
    const last = (kind: string) => open.findLast(({ type }) => type === kind);
    const front = last("dialog") ?? last("details") ?? last("panel");
    if (front === undefined) throw new Error("No dialog, details or panel is open");
    return front.id;
  }

  /** The rows that a user who scrolls would ask for. */
  missingRows(): readonly Said[] {
    return this.#inOrder.flatMap((element) => {
      if (element.type !== "table") return [];
      const count = Math.min(element.rowCount, SCREEN_LIMITS.rowsAtOnce);
      const known = this.#rowsIn(element).length;
      return known >= count ? [] : [{ type: "rows" as const, id: element.id, from: 0, count }];
    });
  }

  #table(label?: string): ScreenElementOf<"table"> {
    return this.element("table", label);
  }

  #rowsIn({ id, rowCount }: ScreenElementOf<"table">): readonly ScreenRow[] {
    const rows = [...(this.#rows.get(id) ?? [])].filter(([at]) => at < rowCount);
    return rows.sort(([a], [b]) => a - b).map(([, row]) => row);
  }

  #only<T extends ScreenElement>(
    found: readonly T[],
    what: string,
    isAlike: (one: ScreenElement) => boolean,
  ): T {
    const [first, second] = found;
    if (first !== undefined && second === undefined) return first;
    const there = list(this.#inOrder.filter(isAlike).map(nameOf));
    throw new Error(
      first === undefined
        ? `The screen has not ${what}, but ${there}`
        : `The screen has more than one of ${what}`,
    );
  }
}

const list = (names: readonly string[]) =>
  names.length === 0 ? "nothing of the kind" : names.map((name) => `'${name}'`).join(", ");

const isOff = (element: ScreenElement) => "disabled" in element && element.disabled === true;
const shortcutOf = (element: ScreenElement) => ("shortcut" in element ? element.shortcut : undefined);

const nameOf = (element: ScreenElement): string =>
  "label" in element
    ? (element.label ?? "")
    : "title" in element
      ? element.title
      : "text" in element
        ? element.text
        : "";

/** The ids inside an element, in the order they are read. */
function idsIn(element: ScreenElement): readonly string[] {
  const {
    header,
    main = [],
    details,
    actions = [],
    children = [],
    menu = [],
    empty,
  } = element as {
    readonly header?: string;
    readonly main?: readonly string[];
    readonly details?: { readonly actions?: readonly string[]; readonly children: readonly string[] };
    readonly actions?: readonly string[];
    readonly children?: readonly string[];
    readonly menu?: readonly string[];
    readonly empty?: { readonly children?: readonly string[] } | string;
  };
  const inEmpty = typeof empty === "object" ? (empty.children ?? []) : [];
  return [
    ...(header === undefined ? [] : [header]),
    ...main,
    ...(details?.actions ?? []),
    ...(details?.children ?? []),
    ...actions,
    ...children,
    ...menu,
    ...inEmpty,
  ];
}

/** What is written in a value, wherever it stands in it. */
const TEXTS = ["label", "title", "subtitle", "name", "text", "value", "was", "info", "error"];
function textsOf(value: unknown): string[] {
  if (typeof value === "string") return [value];
  if (Array.isArray(value)) return value.flatMap(textsOf);
  if (typeof value !== "object" || value === null) return [];
  const own = Object.entries(value);
  const texts = TEXTS.flatMap((key) => own.filter(([name, one]) => name === key && typeof one === "string"));
  const inside = own.filter(([name]) =>
    ["columns", "options", "items", "facts", "details", "empty"].includes(name),
  );
  return [...texts.map(([, one]) => String(one)), ...inside.flatMap(([, one]) => textsOf(one))];
}

const isText = (element: ScreenElement) => element.type === "textView" || element.type === "textEdit";

/** What `focus` calls a field or a text. */
const fieldKey = (element: ScreenElement) =>
  element.type === "textView" || element.type === "textEdit" || "keyed" in element ? element.key : undefined;
