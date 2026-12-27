/** The pages of a document in a column: those near the view are drawn, the others only keep their place. */

import type { FramePage } from "@fdash-app/plugin-sdk/web";
import type { PDFDocumentProxy, PDFPageProxy } from "pdfjs-dist";
import { LayerSelection } from "./layer-selection.ts";
import {
  FIT_WIDTH,
  middleAfter,
  pageInView,
  placeAfter,
  savedView,
  scaleOf,
  stepZoom,
  type Zoom,
} from "./layout.ts";
import type { PageLayer } from "./page-layer.ts";
import { type PageShape, PdfPage, shapeOf } from "./pdf-page.ts";
import { Rest } from "./rest.ts";
import { type PageSpan, SelectedPages } from "./selected-pages.ts";

/** Gap and padding around the pages (`main` in the page's style), left out of the fitted width. */
const STAGE_PADDING_PX = 24;

/** Pages this near the view are drawn, and those beyond the second are let go again, in heights of the view. */
const DRAWN_NEAR = "100% 0px";
const KEPT_NEAR = "300% 0px";

/** Where in the view a part of the text is shown that was not seen. */
const BEFORE = 0.3;

export class PdfView {
  readonly #stage: HTMLElement;
  readonly #first: PageShape;
  readonly #pages: readonly PdfPage[];
  readonly #indexes: ReadonlyMap<Element, number>;
  readonly #near: IntersectionObserver;
  readonly #far: IntersectionObserver;
  /** Pages that are not far away. */
  readonly #kept = new Set<number>();
  readonly #selection: LayerSelection;
  readonly #selected: SelectedPages;
  readonly #rest = new Rest();
  #zoom: Zoom = FIT_WIDTH;
  #current = 0;
  /** Where the view is kept (`page.saveState`), once it is where it was. */
  #keep: FramePage["saveState"] | undefined;
  /** Called when another page is in view, or the zoom is another. */
  onChanged: () => void = () => undefined;
  /** Called when the text of a page came or is let go. */
  onLayers: () => void = () => undefined;

  constructor(stage: HTMLElement, pdf: PDFDocumentProxy, first: PDFPageProxy, tell: (note?: string) => void) {
    this.#stage = stage;
    this.#first = shapeOf(first);
    this.#selection = new LayerSelection(stage);
    const owner = {
      load: (index: number) => pdf.getPage(index + 1),
      rested: () => (isSelecting() ? Promise.resolve() : this.#rest.reached()),
      isInView: (index: number) => index === this.#current,
      keepPlace: (change: () => void) => this.#keepPlace(change),
      onLayer: ({ element }: { readonly element: HTMLElement }, isThere: boolean) => {
        if (isThere) this.#selection.add(element);
        else this.#selection.remove(element);
        this.onLayers();
      },
    };
    this.#pages = Array.from({ length: pdf.numPages }, (_, index) => new PdfPage(index, owner));
    this.#indexes = new Map(this.#pages.map(({ element }, index) => [element, index]));
    stage.append(...this.#pages.map(({ element }) => element));
    this.#selected = new SelectedPages(this.#pages, tell, (last) => this.#dropTexts(last));
    this.#near = new IntersectionObserver((entries) => this.#draw(entries), {
      root: stage,
      rootMargin: DRAWN_NEAR,
    });
    this.#far = new IntersectionObserver((entries) => this.#release(entries), {
      root: stage,
      rootMargin: KEPT_NEAR,
    });
    for (const { element } of this.#pages) this.#far.observe(element);
    stage.addEventListener("scroll", () => this.#rest.moved(), { passive: true });
  }

  get count(): number {
    return this.#pages.length;
  }

  get current(): number {
    return this.#current;
  }

  get zoom(): Zoom {
    return this.#zoom;
  }

  get scale(): number {
    return scaleOf(this.#zoom, this.#first.width, this.#stage.clientWidth - STAGE_PADDING_PX);
  }

  /** Sizes every page for the zoom (a page is taken for as large as the first until it is read). */
  layout(): void {
    const { scale } = this;
    this.#keepPlace(() => {
      for (const page of this.#pages) page.layout(scale, this.#first);
    });
    // Pages in view are drawn again at the new scale.
    for (const { element } of this.#pages) {
      this.#near.unobserve(element);
      this.#near.observe(element);
    }
    this.update();
  }

  /** Goes where the document was left and tells the page of every change from now on. */
  restore(page: Pick<FramePage, "state" | "saveState">): void {
    const saved = savedView(page.state);
    this.#zoom = saved.zoom;
    this.layout();
    if (saved.page > 0) this.goTo(saved.page);
    this.#keep = (state) => page.saveState(state);
  }

  zoomTo(zoom: Zoom): void {
    this.#zoom = zoom;
    this.layout();
  }

  zoomStep(direction: "in" | "out"): void {
    this.zoomTo(stepZoom(this.scale, direction));
  }

  goTo(index: number): void {
    const target = this.#pages[Math.min(this.count - 1, Math.max(0, index))];
    if (target === undefined) return;
    this.#stage.scrollTop = this.#topOf(target) - STAGE_PADDING_PX / 2;
    this.update();
  }

  /** Whether a page is not far away. */
  isKept(index: number): boolean {
    return this.#kept.has(index);
  }

  /** The text of a page, read now when it was not yet. */
  async textOf(index: number): Promise<PageLayer | undefined> {
    return this.#pages[index]?.readText();
  }

  /** Lets the text of a page go that was read for one moment, unless something else needs it. */
  dropText(index: number): void {
    if (!this.#kept.has(index) && !this.#selected.has(index)) this.#pages[index]?.dropText();
  }

  layerOf(index: number): PageLayer | undefined {
    return this.#pages[index]?.layer;
  }

  /** The pages whose text is there. */
  layers(): (readonly [index: number, layer: PageLayer])[] {
    return this.#pages.flatMap(({ layer }, index) => (layer === undefined ? [] : [[index, layer] as const]));
  }

  /** Scrolls a part of the text into view, unless it is seen already, with some of what lies before it. */
  reveal(range: Range): void {
    const part = range.getBoundingClientRect();
    const seen = this.#stage.getBoundingClientRect();
    if (part.top < seen.top || part.bottom > seen.bottom)
      this.#stage.scrollTop += part.top - seen.top - seen.height * BEFORE;
    if (part.left < seen.left || part.right > seen.right)
      this.#stage.scrollLeft += part.left - seen.left - seen.width * BEFORE;
    this.update();
  }

  step(step: -1 | 1): void {
    this.goTo(this.#current + step);
  }

  /** Finds the page in view and says so. */
  update(): void {
    const tops = this.#pages.map((page) => this.#topOf(page));
    this.#current = pageInView(tops, this.#stage.scrollTop, this.#stage.clientHeight);
    this.onChanged();
    this.#keep?.({ page: this.#current, zoom: this.#zoom });
  }

  #topOf({ element }: PdfPage): number {
    return element.offsetTop - this.#stage.offsetTop;
  }

  #boxOf(page: PdfPage) {
    const { offsetLeft, offsetWidth, offsetHeight } = page.element;
    const left = offsetLeft - this.#stage.offsetLeft;
    return { top: this.#topOf(page), left, width: offsetWidth, height: offsetHeight };
  }

  /** The page in view stays where it is while pages above it, or itself, take another size. */
  #keepPlace(change: () => void): void {
    const page = this.#pages[this.#current];
    if (page === undefined) {
      change();
      return;
    }
    const { scrollTop, scrollLeft, clientWidth } = this.#stage;
    const before = this.#boxOf(page);
    change();
    const after = this.#boxOf(page);
    const place = placeAfter(scrollTop, before, after);
    if (place !== scrollTop) this.#stage.scrollTop = place;
    if (after.width !== before.width)
      this.#stage.scrollLeft = middleAfter(scrollLeft, clientWidth, before, after);
  }

  #draw(entries: readonly IntersectionObserverEntry[]): void {
    for (const { isIntersecting, target } of entries)
      if (isIntersecting) void this.#pages[this.#indexes.get(target) ?? -1]?.draw();
  }

  #release(entries: readonly IntersectionObserverEntry[]): void {
    for (const { isIntersecting, target } of entries) {
      const index = this.#indexes.get(target) ?? -1;
      if (isIntersecting) {
        this.#kept.add(index);
        continue;
      }
      this.#kept.delete(index);
      this.#pages[index]?.release();
      if (!this.#selected.has(index)) this.#pages[index]?.dropText();
    }
  }

  /** Lets go the texts that were only kept as they were selected. */
  #dropTexts({ first, last }: PageSpan): void {
    for (let index = first; index <= last; index += 1) this.dropText(index);
  }
}

/** Something is selected: it may go on over the pages that come into view. */
function isSelecting(): boolean {
  return document.getSelection()?.isCollapsed === false;
}
