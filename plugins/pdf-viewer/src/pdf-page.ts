/** One page of the document: a box of its size, drawn when it is near the view, with its text over the drawing. */

import type { PDFPageProxy, RenderTask } from "pdfjs-dist";
import { idle } from "./idle.ts";
import { PageLayer, pageContent } from "./page-layer.ts";

/** The size of a page at scale 1. */
export interface PageShape {
  readonly width: number;
  readonly height: number;
  /** How many of the document's units it takes for one: 1 but for very large pages. */
  readonly userUnit: number;
}

export function shapeOf(page: PDFPageProxy): PageShape {
  const { width, height } = page.getViewport({ scale: 1 });
  return { width, height, userUnit: page.userUnit };
}

/** What a page needs of the document it belongs to. */
export interface PageOwner {
  readonly load: (index: number) => Promise<PDFPageProxy>;
  /** Makes a change that may move what is seen, and moves it back. */
  readonly keepPlace: (change: () => void) => void;
  /** Resolves when the pages are not scrolled, at once while text is selected. */
  readonly rested: () => Promise<void>;
  /** Whether it is the page the header names. */
  readonly isInView: (index: number) => boolean;
  /** The text of a page is there, or it was let go. */
  readonly onLayer: (layer: PageLayer, isThere: boolean) => void;
}

interface Drawing {
  readonly scale: number;
  task?: RenderTask;
}

export class PdfPage {
  readonly element: HTMLElement;
  readonly #index: number;
  readonly #owner: PageOwner;
  /** Its own size, once it is known; until then it is taken for as large as the first page. */
  #shape: PageShape | undefined;
  #scale = 1;
  #canvas: HTMLCanvasElement | undefined;
  #drawing: Drawing | undefined;
  #drawnAt: number | undefined;
  /** What it is drawn at, once its text was read too. */
  #doneAt: number | undefined;
  #layer: PageLayer | undefined;
  #reading: Promise<PageLayer | undefined> | undefined;
  /** Which reading counts: another one after the text was let go. */
  #readings = 0;

  constructor(index: number, owner: PageOwner) {
    this.#index = index;
    this.#owner = owner;
    this.element = document.createElement("div");
    this.element.className = "page";
    this.element.setAttribute("role", "group");
    this.element.setAttribute("aria-label", `Page ${String(index + 1)}`);
    this.element.setAttribute("aria-busy", "true");
  }

  get layer(): PageLayer | undefined {
    return this.#layer;
  }

  /** Takes its size for a scale; what is drawn is stretched until it is drawn again. */
  layout(scale: number, first: PageShape): void {
    this.#scale = scale;
    const { width, height, userUnit } = this.#shape ?? first;
    const { style } = this.element;
    style.setProperty("--page-width", `${String(Math.floor(width * scale))}px`);
    style.setProperty("--page-height", `${String(Math.floor(height * scale))}px`);
    // The name pdf.js gives it in the styles it writes.
    style.setProperty("--total-scale-factor", String(scale * userUnit));
    this.#sayBusy();
  }

  /** Draws it at its scale and lays its text over it, unless that is done already. */
  async draw(): Promise<void> {
    const scale = this.#scale;
    if ((this.#drawing?.scale ?? this.#drawnAt) === scale) return;
    this.#drawing?.task?.cancel();
    const drawing: Drawing = { scale };
    this.#drawing = drawing;
    try {
      const page = await this.#owner.load(this.#index);
      if (this.#drawing !== drawing) return;
      this.#learnShape(page);
      await this.#render(page, drawing);
      // Text takes longer than a frame. That of the page in view comes first; before the others, the next pages are drawn.
      await this.#owner.rested();
      if (!this.#owner.isInView(this.#index)) await idle();
      if (this.#drawnAt !== undefined) await this.readText();
    } catch {
      // Cancelled, or it cannot be drawn: then it is tried again when it comes near the view again.
      if (this.#drawing === drawing) this.#drawing = undefined;
    }
    this.#doneAt = this.#drawnAt;
    this.#sayBusy();
  }

  /** Lets its picture go; its size and its text stay. */
  release(): void {
    this.#drawing?.task?.cancel();
    this.#drawing = undefined;
    this.#drawnAt = undefined;
    this.#doneAt = undefined;
    this.#sayBusy();
    if (this.#canvas === undefined) return;
    // Safari keeps the memory of a canvas that is only taken out.
    this.#canvas.width = 0;
    this.#canvas.remove();
    this.#canvas = undefined;
    void this.#owner.load(this.#index).then((page) => page.cleanup());
  }

  #sayBusy(): void {
    this.element.setAttribute("aria-busy", String(this.#doneAt !== this.#scale));
  }

  /** The text of the page, over it; `undefined` when it cannot be read. */
  readText(): Promise<PageLayer | undefined> {
    this.#reading ??= this.#read();
    return this.#reading;
  }

  dropText(): void {
    this.#reading = undefined;
    this.#readings += 1;
    const layer = this.#layer;
    if (layer === undefined) return;
    this.#layer = undefined;
    layer.element.remove();
    this.#owner.onLayer(layer, false);
  }

  async #read(): Promise<PageLayer | undefined> {
    const mine = this.#readings;
    let layer: PageLayer;
    try {
      const page = await this.#owner.load(this.#index);
      this.#learnShape(page);
      layer = await PageLayer.make(page, await pageContent(page));
    } catch {
      if (this.#readings === mine) this.#reading = undefined;
      return undefined;
    }
    // Let go meanwhile.
    if (this.#readings !== mine) return undefined;
    this.#layer = layer;
    this.element.append(layer.element);
    this.#nameCanvas();
    this.#owner.onLayer(layer, true);
    return layer;
  }

  async #render(page: PDFPageProxy, drawing: Drawing): Promise<void> {
    const viewport = page.getViewport({ scale: drawing.scale });
    const canvas = document.createElement("canvas");
    canvas.setAttribute("data-testid", "pdf-page-picture");
    // Drawn at the screen's pixel density, shown at the page's CSS size.
    const ratio = window.devicePixelRatio || 1;
    canvas.width = Math.floor(viewport.width * ratio);
    canvas.height = Math.floor(viewport.height * ratio);
    // The first picture is seen while it is drawn; a sharper one replaces it when it is ready.
    if (this.#canvas === undefined) this.#show(canvas);
    drawing.task = page.render({
      canvas,
      viewport,
      ...(ratio === 1 ? {} : { transform: [ratio, 0, 0, ratio, 0, 0] }),
    });
    await drawing.task.promise;
    if (this.#drawing !== drawing) return;
    this.#drawing = undefined;
    this.#drawnAt = drawing.scale;
    if (this.#canvas !== canvas) this.#show(canvas);
  }

  #show(canvas: HTMLCanvasElement): void {
    this.#canvas?.remove();
    this.#canvas = canvas;
    this.#nameCanvas();
    this.element.prepend(canvas);
  }

  /** A screen reader reads the text; only of a page without one, as a scan is, it hears of the picture. */
  #nameCanvas(): void {
    const canvas = this.#canvas;
    if (canvas === undefined) return;
    const isPicture = this.#layer?.isEmpty === true;
    canvas.ariaHidden = isPicture ? null : "true";
    canvas.role = isPicture ? "img" : null;
    canvas.ariaLabel = isPicture ? "Picture without text" : null;
  }

  #learnShape(page: PDFPageProxy): void {
    if (this.#shape !== undefined) return;
    const shape = shapeOf(page);
    this.#shape = shape;
    this.#owner.keepPlace(() => this.layout(this.#scale, shape));
  }
}
