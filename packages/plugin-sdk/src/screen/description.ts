import {
  SCREEN_LIMITS,
  SCREEN_ROOT,
  type ScreenElement,
  type ScreenElementOf,
  type ScreenMessage,
  type ScreenMessageType,
  type ScreenRow,
} from "@fdash-app/contracts";
import type { AnyTextView } from "./any-text-view.ts";
import { Arrangements } from "./arrangements.ts";
import {
  type AtCell,
  type Describer,
  describe,
  type Handled,
  inHeader,
  isPlaced,
  type Listener,
  ownKey,
  type Part,
  type Parts,
  type ShortcutHandler,
} from "./part.ts";

/** What outlives the single drawing: how presses go, and what the user interface wants of tables. */
export interface Known
  extends Pick<Describer, "pressState" | "refusal" | "window" | "sort" | "sorter" | "nameOf" | "isClosing"> {
  /** What stands above everything: until it is over, or until the user puts it away. */
  readonly banners: readonly TopBanner[];
  readonly numberOf: (view: AnyTextView) => number;
}

/** A button, or with `action` those of the rows of a table. */
export interface PressPlace {
  readonly id: string;
  readonly action?: string | undefined;
}

export interface TopBanner {
  readonly id: "failure" | "problem";
  readonly text: string;
  readonly onClose?: () => void;
}

type RowsInView = { readonly from: number; readonly rows: readonly ScreenRow[] };

/** One drawing of a view: its elements, the rows in view and who listens. */
export class Description implements Describer {
  readonly elements = new Map<string, ScreenElement>();
  readonly tables = new Map<string, RowsInView>();
  /** The views of texts, by the elements that show them. */
  readonly views = new Map<AnyTextView, string>();
  /** What the log tells the author, by what it is about. */
  readonly advice = new Map<string, string>();
  readonly #listeners = new Map<string, Listener>();
  readonly #known: Known;
  /** The keys that the author gave, by the ids of their parts. */
  readonly #named = new Map<string, string>();
  readonly #ofUser = new Set<string>();
  /** What parts are for that stay when the details are of another record. */
  readonly #about = new Map<string, string>();
  /** The ids of the banners above everything, and of their buttons. */
  readonly #banners = new Set<string>();
  #depth = 0;
  /** Inside a `ui.byRoom`. */
  #arrangements: Arrangements | undefined;
  /** What is described stands in the other arrangement too, and was described for that. */
  #isAgain = false;
  #header: string | undefined;

  /** `shortcuts`: what keys do that belong to no element. */
  constructor(parts: Parts, known: Known, shortcuts: Readonly<Record<string, ShortcutHandler>> = {}) {
    this.#known = known;
    const children = this.children("", parts);
    const names = Object.keys(shortcuts);
    const repeating = Object.entries(shortcuts).flatMap(([name, handler]) =>
      typeof handler === "object" && handler.repeats ? [name] : [],
    );
    this.add({
      type: "screen",
      id: SCREEN_ROOT,
      children: [...this.#top(known.banners), ...children],
      ...(this.#header === undefined ? {} : { header: this.#header }),
      ...(names.length === 0 ? {} : { shortcuts: names }),
      ...(repeating.length === 0 ? {} : { repeats: repeating }),
    });
    this.listen(SCREEN_ROOT, "shortcut", ({ name }) => {
      const handler = shortcuts[name];
      return typeof handler === "object" ? handler.run() : handler?.();
    });
  }

  /** The same drawing with something above it, for when a newer one could not be made. */
  static below(banner: TopBanner, drawing: Description): Description {
    const same = new Description([], { ...drawing.#known, banners: [banner] });
    const { children: top } = same.elements.get(SCREEN_ROOT) as ScreenElementOf<"screen">;
    const root = drawing.elements.get(SCREEN_ROOT) as ScreenElementOf<"screen">;
    const below = root.children.filter((id) => !drawing.#banners.has(id));
    for (const [id, element] of drawing.elements)
      if (!drawing.#banners.has(id)) same.elements.set(id, element);
    for (const [id, key] of drawing.#named) same.#named.set(id, key);
    for (const [id, about] of drawing.#about) same.#about.set(id, about);
    for (const id of drawing.#ofUser) same.#ofUser.add(id);
    same.elements.set(SCREEN_ROOT, { ...root, children: [...top, ...below] });
    for (const [table, rows] of drawing.tables) same.tables.set(table, rows);
    for (const [view, id] of drawing.views) same.views.set(view, id);
    for (const [key, listener] of drawing.#listeners) same.#listeners.set(key, listener);
    return same;
  }

  add(element: ScreenElement): void {
    const known = this.elements.get(element.id);
    if (known === undefined && this.elements.size >= SCREEN_LIMITS.elements)
      throw new Error(`A screen has at most ${SCREEN_LIMITS.elements} elements; show many things in a table`);
    const key = this.#named.get(element.id);
    const now = key === undefined ? element : withKey(element, key);
    if (known !== undefined && JSON.stringify(known) !== JSON.stringify(now)) throw notAlike(now);
    this.elements.set(element.id, now);
  }

  view(view: AnyTextView, id: string): number {
    if ((this.views.get(view) ?? id) !== id)
      throw new Error("A view of a text stands in one place; make another one of the same text");
    this.views.set(view, id);
    return this.#known.numberOf(view);
  }

  /** The number of a view, wherever that stands. */
  numberOf(view: AnyTextView): number {
    return this.#known.numberOf(view);
  }

  nameOf(keys: string | number | readonly (string | number)[]): string {
    return this.#known.nameOf(keys);
  }

  arrangements(id: string, wide: Parts, narrow: Parts) {
    const before = this.#arrangements;
    const inside = before ?? new Arrangements(id);
    this.#arrangements = inside;
    const describeIn = (side: "wide" | "narrow", parts: Parts) =>
      inside.in({ byRoom: id, side }, () => this.children(`${id}.${side}`, parts));
    const both = { wide: describeIn("wide", wide), narrow: describeIn("narrow", narrow) };
    this.#arrangements = before;
    return both;
  }

  children(id: string, parts: Parts, about?: string): string[] {
    this.#depth += 1;
    if (this.#depth > SCREEN_LIMITS.depth)
      throw new Error(`The parts of a screen lie at most ${SCREEN_LIMITS.depth} levels deep`);
    const ids: string[] = [];
    const place = (part: Part, name: string) => {
      const isNamed = part.key !== undefined && !part[isPlaced];
      const own = id === "" ? name : `${id}.${name}`;
      const place = this.#arrangements?.place(part, isNamed ? part.key : undefined, own);
      const child = place?.id ?? own;
      const before = this.#isAgain;
      this.#isAgain = before || place?.isAgain === true;
      if (this.elements.has(child) && !this.#isAgain)
        throw new Error(`Two parts beside each other have the key '${part.key}'`);
      if (isNamed) this.#named.set(child, part[ownKey] ?? part.key ?? "");
      if (about !== undefined) this.#about.set(child, about);
      part[describe](child, this);
      // One that has nothing to show left itself out.
      const isThere = this.elements.has(child);
      this.#isAgain = before;
      if (part[inHeader]) this.#takeHeader(id, child);
      else if (isThere) ids.push(child);
    };
    for (const [index, part] of parts.entries()) {
      if (!part) continue;
      if (isPart(part)) place(part, nameOf(part, index));
      else for (const [at, one] of part.entries()) if (one) place(one, `${index}.${nameOf(one, at)}`);
    }
    this.#depth -= 1;
    return ids;
  }

  #takeHeader(inside: string, header: string): void {
    if (inside !== "") throw new Error("A `ui.header` stands in the screen itself, not inside another part");
    if (this.#header !== undefined) throw new Error("A screen has one `ui.header`");
    this.#header = header;
  }

  listen<T extends ScreenMessageType>(id: string, type: T, listener: Listener<T>): void {
    // The key says the type, so it only ever gets messages of it.
    this.#listeners.set(`${type} ${id}`, listener as unknown as Listener);
  }

  advise(about: string, advice: string): void {
    this.advice.set(about, advice);
  }

  ofUser(id: string): void {
    this.#ofUser.add(id);
  }

  isOfUser(id: string): boolean {
    return this.#ofUser.has(id);
  }

  /** The button asks first or is dangerous, so nobody steps with it; nor with one of a row that is not known here. */
  isGrave({ id, row, action }: Extract<ScreenMessage, { type: "press" }>): boolean {
    const element = this.elements.get(id);
    const rows = this.tables.get(id)?.rows;
    const button =
      row === undefined
        ? element?.type === "button" && element
        : rows?.find(({ key }) => key === row)?.actions?.find((one) => one.id === action);
    return button ? isGraveButton(button) : row !== undefined;
  }

  /** The buttons that are grave in what the user interface has. */
  gravePresses(): readonly PressPlace[] {
    const buttons = [...this.elements.values()].filter((one) => one.type === "button").filter(isGraveButton);
    const ofRows = [...this.tables].flatMap(([id, { rows }]) =>
      rows.flatMap(({ actions = [] }) =>
        actions.filter(isGraveButton).map((action) => ({ id, action: action.id })),
      ),
    );
    return [...buttons.map(({ id }) => ({ id })), ...ofRows];
  }

  pressState(label: string, id: string, row?: string, action?: string) {
    return this.#known.pressState(this.#identity("button", label, id, row), id, row, action);
  }

  refusal(label: string, value: string, id: string, row?: string, column?: string) {
    return this.#known.refusal(this.#identity("field", label, id, row), value, id, row, column);
  }

  isClosing(id: string): boolean {
    return this.#known.isClosing(id);
  }

  /** With another one of these an element is another element, although it stands at the same place. */
  identityOf(id: string): string | undefined {
    const element = this.elements.get(id);
    if (element === undefined) return undefined;
    if (element.type === "button") return this.#identity("button", element.label, id);
    return isField(element) ? this.#identity("field", element.label, id) : element.type;
  }

  #identity(type: string, label: string, id: string, row?: string): string {
    const about = this.#about.get(id) ?? "";
    return row !== undefined || this.#named.has(id) ? `${type}${about}` : `${type}${about} ${label}`;
  }

  /** Whether an element is there that is known by its label, which is another one than in the drawing before. */
  isRelabelled(id: string, before: Description | undefined): boolean {
    const [now, old] = [this.elements.get(id), before?.elements.get(id)];
    return now !== undefined && now.type === old?.type && this.identityOf(id) !== before?.identityOf(id);
  }

  window(id: string) {
    return this.#known.window(id);
  }

  sort(id: string) {
    return this.#known.sort(id);
  }

  sorter(id: string) {
    return this.#known.sorter(id);
  }

  rows(table: string, from: number, rows: readonly ScreenRow[]): void {
    this.tables.set(table, { from, rows });
  }

  /** Who wants to hear a message about an element; nobody when it is gone or disabled by now. */
  listenerOf(message: ScreenMessage & { readonly id: string }): ((atCell: AtCell) => Handled) | undefined {
    const listener = this.#listeners.get(`${message.type} ${message.id}`);
    const element = this.elements.get(message.id);
    const isOff = element !== undefined && "disabled" in element && element.disabled === true;
    return listener === undefined || isOff ? undefined : (atCell) => listener(message, atCell);
  }

  #top(banners: readonly TopBanner[]): string[] {
    return banners.map(({ id, text, onClose }) => {
      const button = `${id}.close`;
      this.#banners.add(id).add(button);
      const children = onClose === undefined ? {} : { children: [button] };
      this.add({ type: "banner", id, tone: "error", text, ...children });
      if (onClose !== undefined) {
        this.add({ type: "button", id: button, label: "Close" });
        this.listen(button, "press", onClose);
      }
      return id;
    });
  }
}

/** The element with the key by which `focus` finds it. */
function withKey(element: ScreenElement, key: string): ScreenElement {
  if (element.type === "textView" || element.type === "textEdit") return { ...element, key };
  return isField(element) ? { ...element, keyed: true, key } : element;
}

function notAlike(element: ScreenElement): Error {
  const name = "label" in element ? element.label : "title" in element ? element.title : element.id;
  const what = `The ${element.type} '${name}' stands in both arrangements of ui.byRoom, but not alike`;
  return new Error(`${what}. Make it once and put it into both, or give the two another \`key\``);
}

/** It asks first or is dangerous. */
const isGraveButton = ({
  confirm,
  style,
}: Partial<Pick<ScreenElementOf<"button">, "confirm" | "style">>): boolean =>
  confirm !== undefined || style === "danger";

const isPart = (part: object): part is Part => !Array.isArray(part);

/** The place or the key; the colon keeps the two apart. */
const nameOf = ({ key }: Part, index: number) => (key === undefined ? String(index) : `:${key}`);

/** The user types or chooses in it. */
const isField = (
  element: ScreenElement,
): element is Exclude<Extract<ScreenElement, { value: unknown }>, { type: "splitter" }> =>
  "value" in element && element.type !== "splitter";
