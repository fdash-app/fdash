/** "Find": joins the search to its row and to the pages, where matches are marked and brought into view. */

import type { FramePage } from "@fdash-app/plugin-sdk/web";
import type { PDFDocumentProxy } from "pdfjs-dist";
import { DocumentSearch } from "./document-search.ts";
import { DocumentTexts } from "./document-texts.ts";
import { FoundMarks, rangesOf } from "./found-marks.ts";
import { Pace } from "./pace.ts";
import type { PdfView } from "./pdf-view.ts";
import type { SearchPanel } from "./search-panel.ts";

export function bindSearch(pdf: PDFDocumentProxy, view: PdfView, panel: SearchPanel, page: FramePage): void {
  const texts = new DocumentTexts(pdf, (page) => view.isKept(page));
  const pace = new Pace();
  /** Pages whose text was read to show a match on them. */
  const read = new Set<number>();
  /** Without this a page that was never near the view would keep its text, as after "Next" in quick succession. */
  const dropTexts = (needed = search.current?.page) => {
    for (const page of read) {
      if (page === needed) continue;
      read.delete(page);
      view.dropText(page);
    }
  };
  const search = new DocumentSearch({
    pages: view.count,
    textOf: (page) => texts.textOf(page),
    place: () => view.current,
    show: async (match) => {
      read.add(match.page);
      dropTexts();
      const layer = await view.textOf(match.page);
      // Another match may be the current one by now.
      if (search.current !== match) {
        dropTexts();
        return;
      }
      if (layer === undefined) return;
      const [range] = rangesOf(layer, [match]);
      if (range !== undefined) view.reveal(range);
    },
    step: () => pace.step(),
    now: () => performance.now(),
  });
  const marks = new FoundMarks(search, () => view.layers());
  view.onLayers = () => marks.draw();
  let marked = search.current;
  let expression = search.expression;
  search.onChanged = () => {
    panel.show();
    if (search.current === marked && search.expression === expression) return;
    marked = search.current;
    expression = search.expression;
    marks.draw();
  };
  panel.onClosed = () => {
    const { current } = search;
    search.clear();
    const layer = current === undefined ? undefined : view.layerOf(current.page);
    const [range] = current === undefined || layer === undefined ? [] : rangesOf(layer, [current]);
    if (range !== undefined) {
      // Selected, so it can be copied and is still seen.
      const selection = document.getSelection();
      selection?.removeAllRanges();
      selection?.addRange(range);
    }
    // Its page is known as selected a moment later.
    dropTexts(current?.page);
  };
  panel.bind(search, page);
}
