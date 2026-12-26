/**
 * The lines of a text in the document. The browser divides them into rows; the shared text logic asks here how high they
 * became and where a place is. The elements stay as long as the text is open, also while its tab is not shown.
 */

import type { TextLayout } from "./text-logic.ts";
import type { LoadedBlock, Spots } from "./text-view.ts";

/** Behind a line, and before one that goes on a line of the file (`crates/text-model/src/places.rs`). */
const [LINE_END, GOES_ON] = ["\u0002", "\u0003"];

/** Rows are all as high, whatever font a character is from. */
const ROOT = "group/text relative font-mono leading-tight [tab-size:4]";
const LINES =
  "m-0 px-2 whitespace-pre group-data-wraps/text:whitespace-pre-wrap group-data-wraps/text:wrap-anywhere";
const TEXT = `${LINES} w-max min-w-full group-data-wraps/text:w-auto`;
const MEASURING = `${LINES} invisible absolute inset-x-0 top-0 h-0 overflow-hidden`;
const BLOCK = "w-max group-data-wraps/text:w-auto [counter-reset:line_var(--before)] [contain-intrinsic-size:var(--width)_var(--height)]";
/** Its size is known, so the browser lays out only the blocks near the view. */
const SHOWN = "[content-visibility:auto]";
const MEASURED = "[content-visibility:visible]";
/** The number is drawn, not written, so it is never selected, copied or found, and a screen reader does not read it. */
const LINE = [
  "min-h-[1lh]",
  "group-data-numbers/text:pl-(--numbers) group-data-numbers/text:before:sticky group-data-numbers/text:before:left-0",
  "group-data-numbers/text:before:-ml-(--numbers) group-data-numbers/text:before:inline-block",
  "group-data-numbers/text:before:w-(--numbers) group-data-numbers/text:before:pr-[2ch]",
  "group-data-numbers/text:before:bg-list-bg group-data-numbers/text:before:text-right",
  "group-data-numbers/text:before:text-muted-fg",
].join(" ");
const BEGINS = `${LINE} [counter-increment:line] group-data-numbers/text:before:content-[var(--number)/""]`;
const GOES = `${LINE} group-data-numbers/text:before:content-["↳"/""]`;

/** Below this many rows a place still belongs to the row over it: rounding. */
const EDGE = 0.05;

type Spot = readonly [block: number, line: number, unit: number];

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

export class PageLayout implements TextLayout {
  readonly root: HTMLElement;
  readonly #text: HTMLElement;
  /** Where new blocks are laid out until they are shown. */
  readonly #measuring: HTMLElement;
  readonly #blocks = new Map<number, HTMLElement>();
  readonly #numbers = new WeakMap<Node, number>();
  readonly #range: Range;
  /** The height of a row and the width of a digit, in pixels. */
  row = 16;
  column = 8;
  #width = 0;
  #numberColumns = 0;

  constructor(document: Document) {
    const make = (name: string, className: string) => {
      const element = document.createElement(name);
      element.className = className;
      return element;
    };
    this.root = make("div", ROOT);
    this.#text = make("pre", TEXT);
    this.#measuring = make("pre", MEASURING);
    this.#measuring.ariaHidden = "true";
    this.root.append(this.#text, this.#measuring);
    this.#range = document.createRange();
  }

  /** Looks at the font and the width again, and answers whether the lines may have other rows now. */
  isAnother(): boolean {
    const before = [this.row, this.column, this.#width].join();
    const probe = this.root.ownerDocument.createElement("div");
    probe.className = "w-[100ch]";
    this.#measuring.append(probe);
    this.column = probe.getBoundingClientRect().width / 100 || this.column;
    probe.remove();
    this.row = Number.parseFloat(getComputedStyle(this.#text).lineHeight) || this.row;
    this.#width = this.root.clientWidth;
    return before !== [this.row, this.column, this.#width].join();
  }

  /** How many columns fit beside the space at the sides. */
  get columns(): number {
    const { paddingLeft, paddingRight } = getComputedStyle(this.#text);
    const sides = Number.parseFloat(paddingLeft) + Number.parseFloat(paddingRight);
    return Math.max(1, Math.floor((this.#width - sides) / this.column + 0.01));
  }

  fit(wraps: boolean, numbers: number): void {
    this.#numberColumns = numbers;
    this.root.toggleAttribute("data-wraps", wraps);
    this.root.toggleAttribute("data-numbers", numbers > 0);
    this.root.style.setProperty("--numbers", `${String(numbers)}ch`);
  }

  lay(id: number, text: string): number {
    const document = this.root.ownerDocument;
    const block = document.createElement("div");
    block.className = BLOCK;
    const lines = text.split(LINE_END);
    lines.pop();
    for (const [index, line] of lines.entries()) {
      const element = document.createElement("div");
      const goesOn = line.startsWith(GOES_ON);
      element.className = goesOn ? GOES : BEGINS;
      element.append(goesOn ? line.slice(1) : line);
      this.#numbers.set(element, index);
      block.append(element);
    }
    this.#numbers.set(block, id);
    this.#blocks.set(id, block);
    this.#measuring.append(block);
    return this.heightOf(id);
  }

  heightOf(id: number): number {
    const block = this.#blocks.get(id);
    if (block === undefined) return 0;
    const isShown = block.classList.replace(SHOWN, MEASURED);
    const { width, height } = block.getBoundingClientRect();
    if (isShown) block.classList.replace(MEASURED, SHOWN);
    block.style.setProperty("--width", `${String(width)}px`);
    block.style.setProperty("--height", `${String(height)}px`);
    return height / this.row;
  }

  widthOf(id: number): number {
    const width = Number.parseFloat(this.#blocks.get(id)?.style.getPropertyValue("--width") ?? "");
    return Math.max(0, (width || 0) / this.column - this.#numberColumns);
  }

  forget(id: number): void {
    this.#blocks.get(id)?.remove();
    this.#blocks.delete(id);
  }

  rowAt(id: number, under: number): readonly [line: number, unit: number] {
    const block = this.#blocks.get(id);
    if (block === undefined) return [0, 0];
    const at = block.getBoundingClientRect().top + (under + EDGE) * this.row;
    const { children } = block;
    const line = firstAt(children.length, (index) => (children[index]?.getBoundingClientRect().bottom ?? at) > at);
    const element = children[line];
    if (element === undefined) return [line, 0];
    const row = Math.floor((at - element.getBoundingClientRect().top) / this.row);
    // Most lines have one row.
    if (row <= 0) return [line, 0];
    return [line, firstAt(element.textContent.length, (unit) => this.#rowOf(element, unit) >= row)];
  }

  topOf(id: number, line: number, unit: number): number {
    const block = this.#blocks.get(id);
    const element = block?.children[line];
    if (block === undefined || element === undefined) return 0;
    const top = element.getBoundingClientRect().top - block.getBoundingClientRect().top;
    return top / this.row + (unit === 0 ? 0 : this.#rowOf(element, unit));
  }

  leftOf(id: number, line: number, unit: number): number {
    const element = this.#blocks.get(id)?.children[line];
    const text = element?.firstChild;
    if (!element || !(text instanceof Text)) return 0;
    this.#range.setStart(text, 0);
    this.#range.setEnd(text, Math.min(unit, text.length));
    return this.#range.getBoundingClientRect().width / this.column;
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

  /** Shows these blocks and lets go no others, and answers whether the document changed. */
  show(blocks: readonly LoadedBlock[]): boolean {
    let isChanged = false;
    let next = this.#text.firstElementChild;
    for (const [id, before] of blocks) {
      const block = this.#blocks.get(id);
      if (block === undefined) continue;
      block.style.setProperty("--before", String(before ?? 0));
      block.style.setProperty("--number", before === null ? '"·"' : "counter(line)");
      if (block === next) next = next.nextElementSibling;
      else {
        block.classList.add(SHOWN);
        this.#text.insertBefore(block, next);
        isChanged = true;
      }
    }
    return isChanged;
  }

  rangeOf([fromBlock, fromLine, fromUnit, toBlock, toLine, toUnit]: Spots): Range | undefined {
    const place = (block: number, line: number) => this.#blocks.get(block)?.children[line]?.firstChild;
    const [from, to] = [place(fromBlock, fromLine), place(toBlock, toLine)];
    if (!(from instanceof Text) || !(to instanceof Text)) return undefined;
    const range = this.root.ownerDocument.createRange();
    range.setStart(from, Math.min(fromUnit, from.length));
    range.setEnd(to, Math.min(toUnit, to.length));
    return range;
  }

  /** What is selected in the document, as far as it is in the text; `undefined` for none. */
  selected(): Spots | undefined {
    const selection = this.root.ownerDocument.getSelection();
    if (selection === null || selection.isCollapsed || selection.rangeCount === 0) return undefined;
    const range = selection.getRangeAt(0);
    if (!range.intersectsNode(this.#text)) return undefined;
    const from = this.#spotOf(range.startContainer, range.startOffset);
    const to = this.#spotOf(range.endContainer, range.endOffset);
    return from === undefined || to === undefined ? undefined : [...from, ...to];
  }

  #spotOf(node: Node, offset: number): Spot | undefined {
    const line = node instanceof Text ? node.parentElement : null;
    const spot = line === null ? undefined : this.#numbered(line, offset);
    if (spot !== undefined) return spot;
    // Between lines or outside of the text: the first line behind the place, else the end of the last one.
    const point = this.#range;
    point.setStart(node, offset);
    point.collapse(true);
    const isBehind = (element: Element | undefined) =>
      element !== undefined && point.comparePoint(element, 0) >= 0;
    const blocks = this.#text.children;
    for (const block of blocks) {
      const { children } = block;
      const index = firstAt(children.length, (at) => isBehind(children[at]));
      const found = children[index];
      if (found !== undefined) return this.#numbered(found, 0);
    }
    const last = blocks[blocks.length - 1]?.lastElementChild;
    return last ? this.#numbered(last, last.textContent.length) : undefined;
  }

  #numbered(line: Element, unit: number): Spot | undefined {
    const [index, block] = [this.#numbers.get(line), line.parentElement];
    const id = block === null ? undefined : this.#numbers.get(block);
    return index === undefined || id === undefined ? undefined : [id, index, unit];
  }
}
