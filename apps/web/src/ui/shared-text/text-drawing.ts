/** Draws the loaded text as lines of the document, so that the browser scrolls, selects and reads it. */

import type { PageMeasure } from "../../infrastructure/text-logic/page-measure.ts";
import type { LoadedBlock, Spots, TextView } from "../../infrastructure/text-logic/text-view.ts";
import { TextPlaces } from "./text-places.ts";

/** Marks between the lines of a block (`crates/text-model/src/places.rs`). */
const [ROW_END, LINE_END, GOES_ON] = ["\u0001", "\u0002", "\u0003"];

/** The number is drawn, not written, so it is never selected, copied or found, and a screen reader does not read it. */
const LINE = [
  "min-h-(--row)",
  "group-data-numbers/text:pl-(--numbers) group-data-numbers/text:before:sticky group-data-numbers/text:before:left-0",
  "group-data-numbers/text:before:-ml-(--numbers) group-data-numbers/text:before:inline-block",
  "group-data-numbers/text:before:w-(--numbers) group-data-numbers/text:before:pr-[2ch]",
  "group-data-numbers/text:before:bg-list-bg group-data-numbers/text:before:text-right",
  "group-data-numbers/text:before:text-muted-fg",
].join(" ");
const COUNTED = `${LINE} [counter-increment:line] group-data-numbers/text:before:content-[counter(line)/""]`;
const UNCOUNTED = `${LINE} group-data-numbers/text:before:content-["·"/""]`;
const CONTINUED = `${LINE} group-data-numbers/text:before:content-["↳"/""]`;

/** Its height is known, so the browser lays out only the blocks near the view. */
const BLOCK =
  "[counter-reset:line_var(--before)] [content-visibility:auto] [contain-intrinsic-block-size:calc(var(--rows)*var(--row))]";

interface DrawnBlock {
  readonly element: HTMLElement;
  readonly before: number | null;
}

export interface TextDrawingElements {
  readonly scroller: HTMLElement;
  readonly text: HTMLElement;
}

const same = (one: Spots | null | undefined, other: Spots | null | undefined) =>
  String(one ?? "") === String(other ?? "");

/** Ranges marked in every text of the window, by the text they are in. */
const MARKS = new Map<string, Map<object, readonly Range[]>>();

function mark(name: string, owner: object, ranges: readonly Range[]): void {
  if (typeof Highlight === "undefined") return;
  const all = MARKS.get(name) ?? new Map<object, readonly Range[]>();
  MARKS.set(name, all);
  if (ranges.length === 0) all.delete(owner);
  else all.set(owner, ranges);
  if (all.size === 0) CSS.highlights.delete(name);
  else CSS.highlights.set(name, new Highlight(...[...all.values()].flat()));
}

export class TextDrawing {
  readonly #scroller: HTMLElement;
  readonly #text: HTMLElement;
  readonly #measure: PageMeasure;
  readonly #places: TextPlaces;
  readonly #textOf: (block: number) => string;
  readonly #blocks = new Map<number, DrawnBlock>();
  /** The selection as it is in the document, as far as this drawing knows. */
  #selected: Spots | null = null;
  /** The same as the browser gives it back, which may name the ends in another way. */
  #readBack: Spots | null = null;
  #marked = "";

  constructor(
    { scroller, text }: TextDrawingElements,
    measure: PageMeasure,
    textOf: (block: number) => string,
  ) {
    this.#scroller = scroller;
    this.#text = text;
    this.#measure = measure;
    this.#places = new TextPlaces(text);
    this.#textOf = textOf;
  }

  /** How many rows and columns fit. */
  size(): readonly [rows: number, columns: number] {
    const { clientHeight, clientWidth } = this.#scroller;
    const { paddingLeft, paddingRight } = getComputedStyle(this.#text);
    const sides = Number.parseFloat(paddingLeft) + Number.parseFloat(paddingRight);
    const { row, column } = this.#measure;
    const columns = Math.max(1, Math.floor((clientWidth - sides) / column + 0.01));
    this.#measure.spare = Math.max(0, clientWidth - sides - columns * column);
    return [clientHeight / row, columns];
  }

  /** Where the browser scrolled to, in rows and columns. */
  scrolled(): readonly [rows: number, columns: number] {
    const { row, column } = this.#measure;
    return [this.#scroller.scrollTop / row, this.#scroller.scrollLeft / column];
  }

  /** The browser moved the text away from where the logic has it. */
  isScrolledBeside(view: TextView): boolean {
    const [rows, columns] = this.scrolled();
    const { row, column } = this.#measure;
    return Math.abs(rows - view.scrolled) * row >= 1 || Math.abs(columns - view.left) * column >= 1;
  }

  draw(view: TextView, isWrapped: boolean): void {
    this.#text.toggleAttribute("data-numbers", view.numberColumns > 0);
    this.#text.style.setProperty("--numbers", `${String(view.numberColumns * this.#measure.column)}px`);
    this.#text.style.setProperty("--row", `${String(this.#measure.row)}px`);
    // Blocks that are not laid out do not say how wide they are.
    const columns = isWrapped ? 0 : view.widest + view.numberColumns;
    this.#text.style.setProperty("--widest", `${String(columns * this.#measure.column)}px`);
    const isChanged = this.#drawBlocks(view.blocks);
    if (isChanged || this.isScrolledBeside(view)) this.#scroll(view, isWrapped);
    this.#mark(view, isChanged);
    this.#select(view.selected, isChanged);
  }

  /** How many columns the widest line has as it is drawn. */
  widest(view: TextView): number {
    const { paddingLeft, paddingRight } = getComputedStyle(this.#text);
    const sides = Number.parseFloat(paddingLeft) + Number.parseFloat(paddingRight);
    return Math.ceil((this.#scroller.scrollWidth - sides) / this.#measure.column - 0.01) - view.numberColumns;
  }

  #scroll(view: TextView, isWrapped: boolean): void {
    const [top, left] = [view.scrolled * this.#measure.row, view.left * this.#measure.column];
    if (Math.abs(this.#scroller.scrollTop - top) >= 1) this.#scroller.scrollTop = top;
    if (!isWrapped && Math.abs(this.#scroller.scrollLeft - left) >= 1) this.#scroller.scrollLeft = left;
  }

  #drawBlocks(blocks: readonly LoadedBlock[]): boolean {
    let isChanged = false;
    const wanted = new Set(blocks.map(([id]) => id));
    for (const [id, { element }] of this.#blocks) {
      if (wanted.has(id)) continue;
      element.remove();
      this.#blocks.delete(id);
      this.#places.blocks.delete(id);
      isChanged = true;
    }
    let next = this.#text.firstElementChild;
    for (const [id, rows, before] of blocks) {
      const drawn = this.#blocks.get(id);
      if (drawn !== undefined && (drawn.before === null) === (before === null)) {
        if (drawn.before !== before) {
          drawn.element.style.setProperty("--before", String(before));
          this.#blocks.set(id, { element: drawn.element, before });
        }
        next = drawn.element.nextElementSibling;
        continue;
      }
      const element = this.#drawBlock(id, rows, before);
      if (drawn === undefined) this.#text.insertBefore(element, next);
      else {
        drawn.element.replaceWith(element);
        next = element.nextElementSibling;
      }
      this.#blocks.set(id, { element, before });
      isChanged = true;
    }
    return isChanged;
  }

  #drawBlock(id: number, rows: number, before: number | null): HTMLElement {
    const document = this.#text.ownerDocument;
    const element = document.createElement("div");
    element.className = BLOCK;
    element.style.setProperty("--rows", String(rows));
    element.style.setProperty("--before", String(before ?? 0));
    const lines = this.#textOf(id).split(LINE_END);
    lines.pop();
    const drawn = lines.map((text, line) => {
      const row = document.createElement("div");
      const goesOn = text.startsWith(GOES_ON);
      row.className = goesOn ? CONTINUED : before === null ? UNCOUNTED : COUNTED;
      for (const [index, part] of (goesOn ? text.slice(1) : text).split(ROW_END).entries()) {
        if (index > 0) row.append(document.createElement("br"));
        row.append(part);
      }
      this.#places.lines.set(row, { block: id, line });
      return row;
    });
    this.#places.blocks.set(id, drawn);
    element.append(...drawn);
    return element;
  }

  #mark({ current, found }: TextView, isChanged: boolean): void {
    const key = JSON.stringify([current, found]);
    if (key === this.#marked && !isChanged) return;
    this.#marked = key;
    const rangesOf = (spots: readonly (Spots | null)[]) =>
      spots.flatMap((each) => (each === null ? [] : (this.#places.rangeOf(each) ?? [])));
    mark("found", this, rangesOf(found));
    mark("current", this, rangesOf([current]));
  }

  /** What the logic selected is selected in the document; what the user selected there stays as it is. */
  #select(selected: Spots | null, isChanged: boolean): void {
    if (same(selected, this.#selected) && !(isChanged && selected !== null)) return;
    this.#selected = selected;
    const now = this.#places.selected();
    if (same(selected, now)) return;
    const selection = this.#text.ownerDocument.getSelection();
    if (selected === null) {
      if (now !== undefined) selection?.removeAllRanges();
      return;
    }
    const range = this.#places.rangeOf(selected);
    if (range === undefined || selection === null) return;
    selection.setBaseAndExtent(range.startContainer, range.startOffset, range.endContainer, range.endOffset);
    this.#readBack = this.#places.selected() ?? null;
  }

  /** What the user selected since; `undefined` when it is what the logic knows already. */
  newlySelected(): Spots | null | undefined {
    const now = this.#places.selected() ?? null;
    if (same(now, this.#selected) || same(now, this.#readBack)) return undefined;
    [this.#selected, this.#readBack] = [now, now];
    return now;
  }

  end(): void {
    mark("found", this, []);
    mark("current", this, []);
  }
}
