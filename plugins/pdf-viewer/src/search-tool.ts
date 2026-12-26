/** "Find": joins the search to its row and to the pages, where matches are marked and brought into view. */

import type { PDFDocumentProxy } from "pdfjs-dist";
import { DocumentSearch } from "./document-search.ts";
import { DocumentTexts } from "./document-texts.ts";
import { FoundMarks, rangesOf } from "./found-marks.ts";
import { Pace } from "./pace.ts";
import type { PdfView } from "./pdf-view.ts";
import type { SearchPanel } from "./search-panel.ts";

export function bindSearch(pdf: PDFDocumentProxy, view: PdfView, panel: SearchPanel): void {
  const texts = new DocumentTexts(pdf, (page) => view.isKept(page));
  const pace = new Pace();
  const search = new DocumentSearch({
    pages: view.count,
    textOf: (page) => texts.textOf(page),
    place: () => view.current,
    show: async (match) => {
      const layer = await view.textOf(match.page);
      // Another match may be the current one by now.
      if (layer === undefined || search.current !== match) return;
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
    if (range === undefined) return;
    // Selected, so it can be copied and is still seen.
    const selection = document.getSelection();
    selection?.removeAllRanges();
    selection?.addRange(range);
  };
  panel.bind(search);
}
