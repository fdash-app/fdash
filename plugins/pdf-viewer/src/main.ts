import {
  type FileAccess,
  type FramePage,
  fileAccess,
  openViewer,
  pageElement,
  viewerChrome,
} from "@fdash-app/plugin-sdk/web";
import { getDocument, InvalidPDFException, PasswordException, type PDFDocumentLoadingTask } from "pdfjs-dist";
import { bindControls, showKeys } from "./controls.ts";
import { PDFJS_DATA_FILES, pdfjsDataUrls } from "./pdf-data.ts";
import { pdfInput } from "./pdf-input.ts";
import { PdfView } from "./pdf-view.ts";
import { SearchPanel } from "./search-panel.ts";
import { bindSearch } from "./search-tool.ts";

/**
 * The PDF viewer's page (brief 8.7, M1-17): pdf.js reads the document fdash opened it on through a
 * capability URL (in ranges, as pages are needed) and draws each page (`PdfPage`) when it scrolls
 * into view (`PdfView`). The browser's own PDF viewer cannot run in a sandboxed page under the plugin CSP, and
 * a sandboxed page cannot start a worker, so pdf.js runs its worker code in the page. Its ranges are
 * read through the SDK's `fileAccess`, which renews an expired URL as on every page.
 */

const element = <T extends HTMLElement>(id: string) => pageElement<T>(document, id);
const pages = element<HTMLElement>("pages");
const position = element<HTMLParagraphElement>("position");
const chrome = viewerChrome({
  status: position,
  notice: element<HTMLParagraphElement>("notice"),
  retry: element<HTMLButtonElement>("retry"),
});
const controls = {
  previous: element<HTMLButtonElement>("previous"),
  next: element<HTMLButtonElement>("next"),
  zoomOut: element<HTMLButtonElement>("zoom-out"),
  fit: element<HTMLButtonElement>("fit"),
  zoomIn: element<HTMLButtonElement>("zoom-in"),
  position,
  zoom: element("zoom"),
};

const find = new SearchPanel(
  {
    row: element("find-panel"),
    field: element<HTMLInputElement>("find-field"),
    opener: element<HTMLButtonElement>("find"),
    closer: element("find-close"),
    previous: element("find-previous"),
    next: element("find-next"),
    matchCase: element<HTMLButtonElement>("find-case"),
    stop: element("find-stop"),
    outcome: element("find-outcome"),
  },
  () => pages.focus(),
);

/** The document being opened or shown, and the transport of its ranges (none for a whole read). */
let loading: PDFDocumentLoadingTask | undefined;
let ranges: { retryFailed(): void } | undefined;
/** The document once it is shown: a failed part is asked again on Retry, not the whole document. */
let shown: PdfView | undefined;

/** Shows why the document is not (fully) shown; `retry` offers Retry (it may work later). */
function fail(text: string, retry = false): void {
  chrome.fail(text, shown !== undefined ? { retry } : { retry, status: "" });
}

/** fdash or the connection is gone (a restart, a dropped connection): Retry may help (m6-plan item 16). */
const unreadable = () => fail("This document could not be read: fdash did not answer.", true);

async function open(access: FileAccess, page: FramePage): Promise<void> {
  const previous = loading;
  loading = undefined;
  await previous?.destroy();
  try {
    // The worker code runs in the page: pdf.js uses it instead of starting a worker.
    (globalThis as { pdfjsWorker?: unknown }).pdfjsWorker = await import("pdfjs-dist/build/pdf.worker.mjs");
    const input = await pdfInput(access, unreadable);
    ranges = "range" in input ? input.range : undefined;
    const task = getDocument({
      ...input,
      ...pdfjsDataUrls(document.baseURI),
      // The page's CSP compiles no WebAssembly: pdf.js uses its JavaScript decoders right away.
      useWasm: false,
    });
    loading = task;
    const pdf = await task.promise;
    const view = new PdfView(pages, pdf, await pdf.getPage(1), (note) => chrome.note(note));
    bindControls(view, controls, page);
    bindSearch(pdf, view, find, page);
    pages.addEventListener("scroll", () => view.update(), { passive: true });
    new ResizeObserver(() => view.layout()).observe(pages);
    shown = view;
    view.restore(page);
  } catch (error) {
    if (error instanceof PasswordException) {
      fail("This document is protected by a password, which this viewer cannot ask for.");
    } else if (error instanceof InvalidPDFException) {
      fail("This file could not be read as a PDF document.");
    } else {
      unreadable();
    }
  }
}

async function start(): Promise<void> {
  const opened = await openViewer(window, { region: pages, chrome, noFile: "No document to show." });
  if (opened === undefined) return;
  showKeys(opened.page, controls);
  find.showKeys(opened.page);
  if (PDFJS_DATA_FILES === 0) {
    fail("No document to show.");
    return;
  }
  const access = fileAccess(opened.page, opened.file.path);
  chrome.onRetry(() => {
    access.forget();
    if (shown === undefined) {
      void open(access, opened.page);
      return;
    }
    ranges?.retryFailed();
    // The status says the page again, not "Reading…".
    shown.update();
  });
  await open(access, opened.page);
}

void start();
