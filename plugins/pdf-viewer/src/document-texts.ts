/** The texts of the pages to be searched. */

import type { PDFDocumentProxy } from "pdfjs-dist";
import { pageContent } from "./page-layer.ts";
import { joinPieces } from "./page-text.ts";
import { TextCache } from "./text-cache.ts";

/** Kept for the next search: some thousand pages full of text, in 16 to 32 MB. */
const MOST_CHARACTERS = 16_000_000;

export class DocumentTexts {
  readonly #pdf: PDFDocumentProxy;
  /** Whether what pdf.js knows of a page is to stay, as it is drawn. */
  readonly #isKept: (page: number) => boolean;
  readonly #texts = new TextCache(MOST_CHARACTERS);
  readonly #damaged = new Set<number>();

  constructor(pdf: PDFDocumentProxy, isKept: (page: number) => boolean) {
    this.#pdf = pdf;
    this.#isKept = isKept;
  }

  /** `undefined` for a damaged page. A lost connection is none: the parts of the file are waited for until Retry. */
  async textOf(index: number): Promise<string | undefined> {
    const known = this.#texts.get(index);
    if (known !== undefined || this.#damaged.has(index)) return known;
    try {
      const page = await this.#pdf.getPage(index + 1);
      const { items } = await pageContent(page);
      const text = joinPieces(items);
      this.#texts.set(index, text);
      if (!this.#isKept(index)) page.cleanup();
      return text;
    } catch {
      this.#damaged.add(index);
      return undefined;
    }
  }
}
