/** What is seen of a text: its lines, how far they are scrolled, what is found and what is selected. */

import type { PageLayout } from "../../infrastructure/text-logic/page-layout.ts";
import type { Spots, TextView } from "../../infrastructure/text-logic/text-view.ts";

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
  readonly #layout: PageLayout;
  /** The selection as it is in the document, as far as this drawing knows. */
  #selected: Spots | null = null;
  /** The same as the browser gives it back, which may name the ends in another way. */
  #readBack: Spots | null = null;
  #marked = "";

  constructor(scroller: HTMLElement, layout: PageLayout) {
    this.#scroller = scroller;
    this.#layout = layout;
  }

  /** How many rows and columns fit. */
  size(): readonly [rows: number, columns: number] {
    return [this.#scroller.clientHeight / this.#layout.row, this.#layout.columns];
  }

  /** Where the browser scrolled to, in rows and columns. */
  scrolled(): readonly [rows: number, columns: number] {
    const { row, column } = this.#layout;
    return [Math.max(0, this.#scroller.scrollTop - this.#space) / row, this.#scroller.scrollLeft / column];
  }

  /** The space over the first line, in pixels, which is only seen at the very beginning. */
  get #space(): number {
    return Number.parseFloat(getComputedStyle(this.#scroller).paddingTop) || 0;
  }

  /** The browser moved the text away from where the logic has it. */
  isScrolledBeside(view: TextView): boolean {
    const { row, column } = this.#layout;
    const [rows, columns] = this.scrolled();
    return Math.abs(rows - view.scrolled) * row >= 1 || Math.abs(columns - view.left) * column >= 1;
  }

  draw(view: TextView): void {
    const isChanged = this.#layout.show(view.blocks);
    if (this.isScrolledBeside(view)) {
      this.#scroller.scrollTop = view.scrolled === 0 ? 0 : view.scrolled * this.#layout.row + this.#space;
      this.#scroller.scrollLeft = view.left * this.#layout.column;
    }
    this.#mark(view, isChanged);
    this.#select(view.selected, isChanged);
  }

  #mark({ current, found }: TextView, isChanged: boolean): void {
    const key = JSON.stringify([current, found]);
    if (key === this.#marked && !isChanged) return;
    this.#marked = key;
    const rangesOf = (spots: readonly (Spots | null)[]) =>
      spots.flatMap((each) => (each === null ? [] : (this.#layout.rangeOf(each) ?? [])));
    mark("found", this, rangesOf(found));
    mark("current", this, rangesOf([current]));
  }

  /** What the logic selected is selected in the document; what the user selected there stays as it is. */
  #select(selected: Spots | null, isChanged: boolean): void {
    if (same(selected, this.#selected) && !(isChanged && selected !== null)) return;
    this.#selected = selected;
    const now = this.#layout.selected();
    if (same(selected, now)) return;
    const selection = this.#scroller.ownerDocument.getSelection();
    if (selected === null) {
      if (now !== undefined) selection?.removeAllRanges();
      return;
    }
    const range = this.#layout.rangeOf(selected);
    if (range === undefined || selection === null) return;
    selection.setBaseAndExtent(range.startContainer, range.startOffset, range.endContainer, range.endOffset);
    this.#readBack = this.#layout.selected() ?? null;
  }

  /** What the user selected since; `undefined` when it is what the logic knows already. */
  newlySelected(): Spots | null | undefined {
    const now = this.#layout.selected() ?? null;
    if (same(now, this.#selected) || same(now, this.#readBack)) return undefined;
    [this.#selected, this.#readBack] = [now, now];
    return now;
  }

  end(): void {
    mark("found", this, []);
    mark("current", this, []);
  }
}
