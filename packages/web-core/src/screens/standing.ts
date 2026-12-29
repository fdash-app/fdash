import { SCREEN_ROOT, type ScreenElement } from "@fdash-app/contracts";
import { childrenOf, type ScreenDescription } from "./description.ts";
import { bordersAmong, type MovedBorders, type Sizes, sizesWith } from "./movable-borders.ts";
import { rowRoom } from "./row-room.ts";

/** The room a screen is drawn in. */
export interface ScreenRoom {
  /** The width of the tab in rem. */
  readonly rem: number;
  /** The unit in rem. */
  readonly unit: number;
  /** Where the user put the splitters, by their ids. */
  readonly borders?: MovedBorders;
}

/** A screen as it stands in its room. */
export interface StandingScreen {
  /**
   * What is drawn, arranged by what is left to arrange: of a `byRoom` the arrangement that is used stands in its place, a row that
   * lacks room is a column, what is left out is gone, and what lies over the screen, wherever it is written, are its last children:
   * details, and then dialogs.
   */
  readonly screen: ScreenDescription;
  /** Every row whose parts stand beside each other, by its id. */
  readonly rows: ReadonlyMap<string, Sizes>;
  /** Says which arrangements are used, how each row stands and what lies over the screen: with another one the same elements stand elsewhere. */
  readonly arrangement: string;
}

/** Under this many units a place has little room: two parts of a row do not fit beside each other. */
const LITTLE_ROOM = 24;
/** A dialog is no wider than this, whatever the tab is. */
const DIALOG_UNITS = 22;

const ARRANGES: ReadonlySet<ScreenElement["type"]> = new Set(["row", "byRoom", "details", "dialog"]);

/** Decides for every user interface how a screen uses its room; the plugin hears nothing of it. */
export function standing(screen: ScreenDescription, room: ScreenRoom): StandingScreen {
  if (![...screen.elements.values()].some(({ type }) => ARRANGES.has(type)))
    return { screen, rows: new Map(), arrangement: "" };
  return new Placing(screen, room).placed();
}

/** One walk from the screen down, with the width that each part gets. */
class Placing {
  readonly #from: ScreenDescription;
  readonly #room: ScreenRoom;
  readonly #tab: number;
  readonly #elements = new Map<string, ScreenElement>();
  readonly #rows = new Map<string, Sizes>();
  readonly #covering: string[] = [];
  readonly #dialogs: string[] = [];
  readonly #used: string[] = [];

  constructor(from: ScreenDescription, room: ScreenRoom) {
    this.#from = from;
    this.#room = room;
    this.#tab = room.rem / room.unit;
  }

  placed(): StandingScreen {
    const root = this.#from.elements.get(SCREEN_ROOT);
    if (root?.type === "screen") {
      const children = this.#children(root.children, this.#tab);
      if (root.header !== undefined) this.#children([root.header], this.#tab);
      this.#elements.set(SCREEN_ROOT, {
        ...root,
        children: [...children, ...this.#covering, ...this.#dialogs],
      });
    }
    return {
      screen: { ...this.#from, elements: this.#elements },
      rows: this.#rows,
      arrangement: this.#used.join(" "),
    };
  }

  /** Places what stands below each other in a width, and answers what is there. */
  #children(ids: readonly string[], width: number): string[] {
    return this.#chosen(ids, width).flatMap((element) => {
      // Only a row has something they could stand beside.
      if (element.type === "details" || element.type === "dialog") {
        this.#lift(element, width);
        return [];
      }
      this.#place(element, width);
      return [element.id];
    });
  }

  /** The elements at a place, with the arrangement for its room instead of each `byRoom`. */
  #chosen(ids: readonly string[], width: number): ScreenElement[] {
    return ids.flatMap((id) => {
      const element = this.#from.elements.get(id);
      if (element?.type !== "byRoom") return element ?? [];
      const isNarrow = width < LITTLE_ROOM;
      this.#used.push(`${id}:${isNarrow ? "narrow" : "wide"}`);
      return this.#chosen(isNarrow ? element.narrow : element.wide, width);
    });
  }

  /** What does not stand where it is written: details and dialogs lie over the screen, and the rest is left out. */
  #lift(element: ScreenElement, width: number): void {
    if (element.type === "dialog") {
      // Before those that are written in it, which lie over it.
      this.#dialogs.push(element.id);
      this.#place(element, width);
    } else if (element.type === "details" && element.open === true) {
      this.#used.push(`${element.id}:over`);
      this.#place(element, this.#tab);
      this.#covering.push(element.id);
    } else this.#leaveOut(childrenOf(element), width);
  }

  /** A dialog is a question, so it is asked also where the part it is written in does not show. */
  #leaveOut(ids: readonly string[], width: number): void {
    for (const element of this.#chosen(ids, width))
      if (element.type === "dialog") this.#lift(element, width);
      else this.#leaveOut(childrenOf(element), width);
  }

  #place(element: ScreenElement, width: number): void {
    this.#elements.set(element.id, element);
    if (element.type === "row") this.#row(element, width);
    else if ("children" in element && element.children !== undefined) {
      const inside = element.type === "dialog" ? Math.min(this.#tab, DIALOG_UNITS) : width;
      this.#leaves(childrenOf(element).filter((id) => !element.children?.includes(id)));
      const children = this.#children(element.children, inside);
      this.#elements.set(element.id, { ...element, children });
    } else this.#leaves(childrenOf(element));
  }

  /** Buttons at a title or in a menu: there is nothing to arrange in them. */
  #leaves(ids: readonly string[]): void {
    for (const id of ids) {
      const element = this.#from.elements.get(id);
      if (element !== undefined) this.#elements.set(id, element);
    }
  }

  #row(row: ScreenElement & { readonly type: "row" }, width: number): void {
    const parts = this.#chosen(row.children, width);
    const room = rowRoom(parts, width);
    const stay = new Set(room.stands === "beside" ? room.parts.map(({ id }) => id) : room.ids);
    this.#used.push(`${row.id}:${room.stands}`);
    const { type: _, ...own } = row;
    if (room.stands === "below") {
      this.#elements.set(row.id, { ...own, type: "column", children: [...stay] });
      for (const part of parts)
        if (stay.has(part.id)) this.#place(withoutWidth(part), width);
        else this.#lift(part, width);
      return;
    }
    const places = bordersAmong(parts, room.parts);
    const sizes = sizesWith(room.parts, places, width, this.#room.borders ?? {});
    this.#rows.set(row.id, sizes);
    this.#elements.set(row.id, { ...row, children: [...stay] });
    for (const part of parts)
      if (stay.has(part.id)) this.#place(part, sizes.sizes.get(part.id) ?? width);
      else this.#lift(part, width);
  }
}

/** What a part takes of a width says nothing about its height. */
function withoutWidth(part: ScreenElement): ScreenElement {
  if (part.type !== "row" && part.type !== "column") return part;
  const { shares: _shares, units: _units, ...own } = part;
  return own;
}
