/** The loaded lines of a text in the document, and which character is where. The browser divides them into rows. */

import type { TextBlockDto, TextSpanDto, TextSpotDto } from "@fdash-app/contracts";

/** Behind a line, and before one that goes on a line of the file (`rust/shared/text-model/src/view/places.rs`). */
const [LINE_END, GOES_ON] = ["\u0002", "\u0003"];

/** Rows are all as high, whatever font a character is from. */
const TEXT = [
  "group/text m-0 min-w-full w-max px-2 font-mono leading-tight whitespace-pre [tab-size:4] data-begins:pt-2",
  "data-wraps:w-auto data-wraps:whitespace-pre-wrap data-wraps:wrap-anywhere",
].join(" ");
const BLOCK = "w-max group-data-wraps/text:w-auto [contain-intrinsic-size:var(--width)_var(--height)]";
/** Its size is known, so the browser lays out only the blocks near the view. */
const MEASURED = "[content-visibility:auto]";
/** The number is drawn, not written, so it is never selected, copied or found, and a screen reader does not read it. */
const LINE = [
  "min-h-[1lh]",
  // At the first line and not at the block: lines of a block that is laid out by itself (`MEASURED`) do not count on from outside it.
  "first:[counter-reset:line_var(--before)]",
  "group-data-numbers/text:pl-(--numbers)",
  // Wrapped lines go nowhere sideways, and the number would stick to whatever around the text can scroll.
  "group-data-numbers/text:group-not-data-wraps/text:before:sticky group-data-numbers/text:before:left-0",
  "group-data-numbers/text:before:-ml-(--numbers) group-data-numbers/text:before:inline-block",
  "group-data-numbers/text:before:w-(--numbers) group-data-numbers/text:before:pr-[2ch]",
  "group-data-numbers/text:before:bg-list-bg group-data-numbers/text:before:text-right",
  "group-data-numbers/text:before:text-muted-fg",
].join(" ");
const BEGINS = `${LINE} [counter-increment:line] group-data-numbers/text:before:content-[var(--number)/""]`;
const GOES = `${LINE} group-data-numbers/text:before:content-["↳"/""]`;

/** So many pixels of a row do not count: rounding. */
const EDGE = 2;

/** The first of `count` places in a row for which `isAt` holds, as it does for all after it; else `count`. */
function firstAt(count: number, isAt: (index: number) => boolean): number {
  let [low, high] = [0, count];
  while (low < high) {
    const middle = (low + high) >> 1;
    if (isAt(middle)) high = middle;
    else low = middle + 1;
  }
  return low;
}

export class TextLines {
  readonly root: HTMLElement;
  readonly #blocks = new Map<number, HTMLElement>();
  /** Which block of the text and which line of its block an element is. */
  readonly #numbers = new WeakMap<Node, number>();
  readonly #range: Range;

  constructor() {
    this.root = document.createElement("pre");
    this.root.className = TEXT;
    this.#range = document.createRange();
  }

  /** Puts these blocks into the document in place of those there, and answers whether any came or went. */
  show(blocks: readonly TextBlockDto[], linesOf: (id: number) => string): boolean {
    const wanted = new Set(blocks.map(({ id }) => id));
    let isChanged = false;
    for (const [id, block] of this.#blocks) {
      if (wanted.has(id)) continue;
      block.remove();
      this.#blocks.delete(id);
      isChanged = true;
    }
    const added: HTMLElement[] = [];
    let next = this.root.firstElementChild;
    for (const { id, before } of blocks) {
      let block = this.#blocks.get(id);
      if (block !== undefined) next = block.nextElementSibling;
      else {
        block = this.#made(id, linesOf(id));
        this.root.insertBefore(block, next);
        added.push(block);
      }
      block.style.setProperty("--before", String(before ?? 0));
      block.style.setProperty("--number", before === null ? '"·"' : "counter(line)");
    }
    this.#measure(added);
    return isChanged || added.length > 0;
  }

  /** The rows are others now: the width, the font or the wrapping changed. */
  measure(): void {
    this.#measure([...this.#blocks.values()]);
  }

  #measure(blocks: readonly HTMLElement[]): void {
    for (const block of blocks) block.classList.remove(MEASURED);
    const boxes = blocks.map((block) => block.getBoundingClientRect());
    for (const [index, block] of blocks.entries()) {
      block.style.setProperty("--width", `${String(boxes[index]?.width ?? 0)}px`);
      block.style.setProperty("--height", `${String(boxes[index]?.height ?? 0)}px`);
      block.classList.add(MEASURED);
    }
  }

  #made(id: number, text: string): HTMLElement {
    const { ownerDocument } = this.root;
    const block = ownerDocument.createElement("div");
    block.className = BLOCK;
    const lines = text.split(LINE_END);
    lines.pop();
    for (const [index, line] of lines.entries()) {
      const element = ownerDocument.createElement("div");
      const goesOn = line.startsWith(GOES_ON);
      element.className = goesOn ? GOES : BEGINS;
      element.append(goesOn ? line.slice(1) : line);
      this.#numbers.set(element, index);
      block.append(element);
    }
    this.#numbers.set(block, id);
    this.#blocks.set(id, block);
    return block;
  }

  /** The height of a row, in pixels. */
  get row(): number {
    return Number.parseFloat(getComputedStyle(this.root).lineHeight) || 16;
  }

  /** Where the row begins that is at this height of the window; the end of the text for a place under it. */
  rowAt(y: number): TextSpotDto | undefined {
    const at = y + EDGE;
    const { children } = this.root;
    const isUnder = (element: Element | undefined) => (element?.getBoundingClientRect().bottom ?? at) > at;
    const block = children[firstAt(children.length, (index) => isUnder(children[index]))];
    if (block === undefined) return this.#end();
    const line = block.children[firstAt(block.children.length, (index) => isUnder(block.children[index]))];
    if (line === undefined) return undefined;
    const row = Math.floor((at - line.getBoundingClientRect().top) / this.row);
    // Most lines have one row.
    const unit = row <= 0 ? 0 : firstAt(line.textContent.length, (index) => this.#rowOf(line, index) >= row);
    return this.#spot(line, unit);
  }

  /** The top of the row with a character, in the window; `undefined` when it is not loaded. */
  topOf({ block, line, unit }: TextSpotDto): number | undefined {
    const element = this.#blocks.get(block)?.children[line];
    if (element === undefined) return undefined;
    return element.getBoundingClientRect().top + (unit === 0 ? 0 : this.#rowOf(element, unit) * this.row);
  }

  /** The number of the row in its line that a character is in. */
  #rowOf(line: Element, unit: number): number {
    const text = line.firstChild;
    if (!(text instanceof Text) || text.length === 0) return 0;
    const at = Math.min(unit, text.length - 1);
    this.#range.setStart(text, at);
    this.#range.setEnd(text, at + 1);
    const box = this.#range.getClientRects()[0];
    if (box === undefined) return 0;
    return Math.max(0, Math.floor((box.top + box.height / 2 - line.getBoundingClientRect().top) / this.row));
  }

  isFirst({ block, line, unit }: TextSpotDto): boolean {
    return line === 0 && unit === 0 && this.#blocks.get(block) === this.root.firstElementChild;
  }

  rangeOf(span: TextSpanDto): Range | undefined {
    const textOf = ({ block, line }: TextSpotDto) => this.#blocks.get(block)?.children[line]?.firstChild;
    const [from, to] = [textOf(span.from), textOf(span.to)];
    if (!(from instanceof Text) || !(to instanceof Text)) return undefined;
    const range = this.root.ownerDocument.createRange();
    range.setStart(from, Math.min(span.from.unit, from.length));
    range.setEnd(to, Math.min(span.to.unit, to.length));
    return range;
  }

  /** What is selected in the document, as far as it is in the text; `undefined` for none. */
  selected(): TextSpanDto | undefined {
    const selection = this.root.ownerDocument.getSelection();
    if (selection === null || selection.isCollapsed || selection.rangeCount === 0) return undefined;
    const range = selection.getRangeAt(0);
    if (!range.intersectsNode(this.root)) return undefined;
    const from = this.#named(this.#spotOf(range.startContainer, range.startOffset));
    const to = this.#named(this.#spotOf(range.endContainer, range.endOffset));
    return from === undefined || to === undefined ? undefined : { from, to };
  }

  /** Whether all lines that are loaded are selected. Browsers leave out a line break at the end. */
  isAllSelected(): boolean {
    const span = this.selected();
    const selected = span === undefined ? undefined : this.rangeOf(span);
    if (selected === undefined) return false;
    const rest = selected.cloneRange();
    rest.selectNodeContents(this.root);
    rest.setEnd(selected.startContainer, selected.startOffset);
    const before = String(rest);
    rest.selectNodeContents(this.root);
    rest.setStart(selected.endContainer, selected.endOffset);
    return /^\n*$/.test(before + String(rest));
  }

  /** A place as the logic names it: the end of a line is the beginning of the next one. */
  #named(spot: TextSpotDto | undefined): TextSpotDto | undefined {
    const block = spot === undefined ? undefined : this.#blocks.get(spot.block);
    const line = block?.children[spot?.line ?? 0];
    if (spot === undefined || line?.textContent.length !== spot.unit) return spot;
    const next = line.nextElementSibling ?? block?.nextElementSibling?.firstElementChild;
    return next ? this.#spot(next, 0) : spot;
  }

  #spotOf(node: Node, offset: number): TextSpotDto | undefined {
    const line = node instanceof Text ? node.parentElement : null;
    const spot = line === null ? undefined : this.#spot(line, offset);
    if (spot !== undefined) return spot;
    // Between lines or outside of the text: the first line behind the place, else the end of the last one.
    const point = this.#range;
    point.setStart(node, offset);
    point.collapse(true);
    const isBehind = (element: Element | undefined) =>
      element !== undefined && point.comparePoint(element, 0) >= 0;
    for (const { children } of this.root.children) {
      const found = children[firstAt(children.length, (index) => isBehind(children[index]))];
      if (found !== undefined) return this.#spot(found, 0);
    }
    return this.#end();
  }

  /** Behind the last loaded character, its line feed included. */
  #end(): TextSpotDto | undefined {
    const last = this.root.lastElementChild?.lastElementChild;
    return last ? this.#spot(last, last.textContent.length) : undefined;
  }

  #spot(line: Element, unit: number): TextSpotDto | undefined {
    const [index, block] = [this.#numbers.get(line), line.parentElement];
    const id = block === null ? undefined : this.#numbers.get(block);
    return index === undefined || id === undefined ? undefined : { block: id, line: index, unit };
  }
}
