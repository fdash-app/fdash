/** The texts of the pages to be searched. They are kept, as they are small: some KB for a page full of text. */

import type { PDFDocumentProxy } from "pdfjs-dist";
import { pageContent } from "./page-layer.ts";
import { joinPieces } from "./page-text.ts";

export class DocumentTexts {
  readonly #pdf: PDFDocumentProxy;
  /** Whether what pdf.js knows of a page is to stay, as it is drawn. */
  readonly #isKept: (page: number) => boolean;
  readonly #texts = new Map<number, string>();

  constructor(pdf: PDFDocumentProxy, isKept: (page: number) => boolean) {
    this.#pdf = pdf;
    this.#isKept = isKept;
  }

  async textOf(index: number): Promise<string> {
    const known = this.#texts.get(index);
    if (known !== undefined) return known;
    const page = await this.#pdf.getPage(index + 1);
    const { items } = await pageContent(page);
    const text = joinPieces(items);
    this.#texts.set(index, text);
    if (!this.#isKept(index)) page.cleanup();
    return text;
  }
}
