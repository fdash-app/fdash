/**
 * The pages the selection goes over. Their text stays, however far away they are, and that of pages never seen (between two
 * places far apart, or of "Select all") is read, up to a limit; what is not in the selection is said.
 */

import { Pace } from "./pace.ts";
import type { PdfPage } from "./pdf-page.ts";

/** The first and the last page of a part of the document, from 0. */
export interface PageSpan {
  readonly first: number;
  readonly last: number;
}

/** Texts of more pages are not kept, as each takes a few hundred elements. */
const MOST_PAGES = 100;

export class SelectedPages {
  readonly #pages: readonly PdfPage[];
  readonly #tell: (note?: string) => void;
  readonly #onLeft: (last: PageSpan) => void;
  #span: PageSpan | undefined;
  #hasTold = false;

  /** `onLeft` is told of the pages that were selected before. */
  constructor(pages: readonly PdfPage[], tell: (note?: string) => void, onLeft: (last: PageSpan) => void) {
    this.#pages = pages;
    this.#tell = tell;
    this.#onLeft = onLeft;
    document.addEventListener("selectionchange", () => this.#look());
    document.addEventListener("copy", () => {
      const { all, read } = this.#counts();
      if (read < all) this.#say(`Copied the text of ${String(read)} of ${String(all)} pages.`);
    });
  }

  has(index: number): boolean {
    return this.#span !== undefined && this.#span.first <= index && index <= this.#span.last;
  }

  #look(): void {
    const last = this.#span;
    const span = this.#selectedSpan();
    if (span?.first === last?.first && span?.last === last?.last) return;
    this.#span = span;
    if (this.#hasTold) this.#say(undefined);
    if (last !== undefined) this.#onLeft(last);
    if (span !== undefined && span.last > span.first) void this.#read(span);
  }

  async #read(span: PageSpan): Promise<void> {
    const pace = new Pace();
    const end = Math.min(span.last, span.first + MOST_PAGES - 1);
    for (let index = span.first; index <= end; index += 1) {
      const page = this.#pages[index];
      if (page === undefined || page.layer !== undefined) continue;
      await pace.step();
      if (this.#span !== span) return;
      await page.readText();
    }
    const { all, read } = this.#counts();
    if (this.#span === span && read < all)
      this.#say(`Selected: the text of ${String(read)} of ${String(all)} pages.`);
  }

  #counts(): { readonly all: number; readonly read: number } {
    const span = this.#span;
    if (span === undefined) return { all: 0, read: 0 };
    const pages = this.#pages.slice(span.first, span.last + 1);
    return { all: pages.length, read: pages.filter(({ layer }) => layer !== undefined).length };
  }

  #say(note: string | undefined): void {
    this.#hasTold = note !== undefined;
    this.#tell(note);
  }

  #selectedSpan(): PageSpan | undefined {
    const selection = document.getSelection();
    if (selection === null || selection.isCollapsed || selection.rangeCount === 0) return undefined;
    const range = selection.getRangeAt(0);
    const isIn = ({ element }: PdfPage) => range.intersectsNode(element);
    const first = this.#pages.findIndex(isIn);
    return first === -1 ? undefined : { first, last: this.#pages.findLastIndex(isIn) };
  }
}
