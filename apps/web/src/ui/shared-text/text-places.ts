/** Places in the drawn text (`Spots`) as places of the document, and back. */

import type { Spots } from "../../infrastructure/text-logic/text-view.ts";

export interface DrawnLine {
  readonly block: number;
  readonly line: number;
}

type Spot = readonly [block: number, line: number, unit: number];
type Point = readonly [node: Node, offset: number];

export class TextPlaces {
  /** The drawn lines, by block. */
  readonly blocks = new Map<number, readonly HTMLElement[]>();
  readonly lines = new WeakMap<Node, DrawnLine>();
  readonly #text: HTMLElement;

  constructor(text: HTMLElement) {
    this.#text = text;
  }

  rangeOf(spots: Spots): Range | undefined {
    const from = this.#pointOf([spots[0], spots[1], spots[2]]);
    const to = this.#pointOf([spots[3], spots[4], spots[5]]);
    if (from === undefined || to === undefined) return undefined;
    const range = this.#text.ownerDocument.createRange();
    range.setStart(...from);
    range.setEnd(...to);
    return range;
  }

  #pointOf([block, line, unit]: Spot): Point | undefined {
    const element = this.blocks.get(block)?.[line];
    if (element === undefined) return undefined;
    let left = unit;
    for (const child of element.childNodes) {
      if (!(child instanceof Text)) continue;
      // At the end of a row the place is the beginning of the next one.
      if (left < child.length || (left === child.length && child.nextSibling === null)) return [child, left];
      left -= child.length;
    }
    return [element, element.childNodes.length];
  }

  /** What is selected in the document, as far as it is in the text; `undefined` for none. */
  selected(): Spots | undefined {
    const selection = this.#text.ownerDocument.getSelection();
    if (selection === null || selection.isCollapsed || selection.rangeCount === 0) return undefined;
    const range = selection.getRangeAt(0);
    if (!range.intersectsNode(this.#text)) return undefined;
    const from = this.#spotOf(range.startContainer, range.startOffset);
    const to = this.#spotOf(range.endContainer, range.endOffset);
    return from === undefined || to === undefined ? undefined : [...from, ...to];
  }

  #spotOf(node: Node, offset: number): Spot | undefined {
    const line = this.#lineAround(node);
    const place = line === undefined ? undefined : this.lines.get(line);
    if (line !== undefined && place !== undefined) {
      const before = this.#text.ownerDocument.createRange();
      before.setStart(line, 0);
      before.setEnd(node, offset);
      return [place.block, place.line, before.toString().length];
    }
    // Between lines or outside of the text: the first line behind the place, else the end of the last one.
    const point = this.#text.ownerDocument.createRange();
    point.setStart(node, offset);
    const all = [...this.blocks].flatMap(([block, lines]) =>
      lines.map((element, index) => ({ block, index, element })),
    );
    const next = all.find(({ element }) => point.comparePoint(element, 0) >= 0);
    if (next !== undefined) return [next.block, next.index, 0];
    const last = all.at(-1);
    return last === undefined
      ? undefined
      : [last.block, last.index, last.element.textContent?.length ?? 0];
  }

  #lineAround(node: Node): Node | undefined {
    for (let at: Node | null = node; at !== null && at !== this.#text; at = at.parentNode)
      if (this.lines.has(at)) return at;
    return undefined;
  }
}
