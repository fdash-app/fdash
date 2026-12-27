/** Marks the matches on the pages whose text is there, with the browser's custom highlights: the text itself stays as it is. */

import type { DocumentSearch } from "./document-search.ts";
import { matchesIn } from "./find-text.ts";
import type { PageLayer } from "./page-layer.ts";
import { joinPieces, partsOf, type TextSpan } from "./page-text.ts";

/** The part of a page's text a match is; from its first piece to its last. */
export function rangesOf(layer: PageLayer, spans: readonly TextSpan[]): Range[] {
  return partsOf(layer.items, spans).flatMap((parts) => {
    const [first, last] = [parts[0], parts.at(-1)];
    const start = first === undefined ? null : layer.pieces[first.piece]?.firstChild;
    const end = last === undefined ? null : layer.pieces[last.piece]?.firstChild;
    if (first === undefined || last === undefined || !start || !end) return [];
    const range = document.createRange();
    range.setStart(start, first.from);
    range.setEnd(end, last.to);
    return [range];
  });
}

export class FoundMarks {
  readonly #search: DocumentSearch;
  readonly #layers: () => Iterable<readonly [page: number, layer: PageLayer]>;
  /** Of the matches of a layer, for the expression they were found with. */
  #known = new Map<PageLayer, readonly Range[]>();
  #expression: RegExp | undefined;

  constructor(search: DocumentSearch, layers: () => Iterable<readonly [page: number, layer: PageLayer]>) {
    this.#search = search;
    this.#layers = layers;
  }

  /** To be called when the search changed, or the text of a page came or went. */
  draw(): void {
    const { current, expression } = this.#search;
    if (expression !== this.#expression) this.#known = new Map();
    this.#expression = expression;
    if (current === undefined || expression === undefined) {
      mark("current", []);
      mark("found", []);
      return;
    }
    const known = new Map<PageLayer, readonly Range[]>();
    let currentRange: Range | undefined;
    const found: Range[] = [];
    for (const [page, layer] of this.#layers()) {
      const ranges =
        this.#known.get(layer) ?? rangesOf(layer, matchesIn(joinPieces(layer.items), expression));
      known.set(layer, ranges);
      if (page === current.page) [currentRange] = rangesOf(layer, [current]);
      for (const range of ranges) if (!isSame(range, currentRange)) found.push(range);
    }
    this.#known = known;
    mark("current", currentRange === undefined ? [] : [currentRange]);
    mark("found", found);
  }
}

function isSame(one: Range, other: Range | undefined): boolean {
  return one.startContainer === other?.startContainer && one.startOffset === other.startOffset;
}

function mark(name: "current" | "found", ranges: readonly Range[]): void {
  // Not every browser has them; there the current match is selected when the search is closed.
  if (!("highlights" in CSS)) return;
  if (ranges.length === 0) {
    CSS.highlights.delete(name);
    return;
  }
  const highlight = new Highlight();
  // One by one: a call takes only so many arguments.
  for (const range of ranges) highlight.add(range);
  CSS.highlights.set(name, highlight);
}
