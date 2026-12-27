/** The text of a page, transparent over its picture, so it can be selected and read aloud. */

import { type PDFPageProxy, TextLayer } from "pdfjs-dist";
import type { TextContent, TextItem } from "pdfjs-dist/types/src/display/api.js";

/** What the text of a page is made of: pieces in reading order, as pdf.js finds them. */
export interface PageContent {
  readonly items: readonly TextItem[];
  readonly styles: TextContent["styles"];
  readonly lang: string | null;
}

export async function pageContent(page: PDFPageProxy): Promise<PageContent> {
  // Ligatures come as their letters (pdf.js does that by itself).
  const { items, styles, lang } = await page.getTextContent();
  const pieces = items.filter((item) => "str" in item);
  // As people type them: a letter with its accent is one character.
  return { items: pieces.map((item) => ({ ...item, str: clean(item.str) })), styles, lang };
}

const clean = (text: string) => text.replaceAll("\0", "").normalize("NFC");

/**
 * Whether the browser may skip the text of pages out of view (`skipped` in the page's style). Chromium and Firefox do and still
 * select all of it; WebKit leaves it out of "Select all" and would scroll hardly better.
 */
const MAY_SKIP = CSS.supports("-moz-user-select", "none") || navigator.userAgent.includes("Chrome/");

export class PageLayer {
  /** Positioned by the styles pdf.js writes and those of `.textLayer`, for any scale (`--total-scale-factor`). */
  readonly element: HTMLElement;
  readonly items: PageContent["items"];
  /** The element of each piece; that of one without text is not in the page. */
  readonly pieces: readonly HTMLElement[];

  private constructor(element: HTMLElement, items: PageContent["items"], pieces: readonly HTMLElement[]) {
    this.element = element;
    this.items = items;
    this.pieces = pieces;
  }

  static async make(page: PDFPageProxy, content: PageContent): Promise<PageLayer> {
    const element = document.createElement("div");
    element.className = MAY_SKIP ? "textLayer skipped" : "textLayer";
    const layer = new TextLayer({
      textContentSource: { ...content, items: [...content.items] },
      container: element,
      viewport: page.getViewport({ scale: 1 }),
    });
    await layer.render();
    return new PageLayer(element, content.items, layer.textDivs);
  }

  get isEmpty(): boolean {
    return this.items.every(({ str }) => str.trim() === "");
  }
}
