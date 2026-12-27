/**
 * Selecting text in the layers of the pages without jumps. The pieces of a layer lie side by side with nothing between them, and
 * a browser takes the pointer beside them for the end of the layer. So while text is selected an empty element fills each layer
 * under its pieces. Where it cannot be selected, newer browsers leave the selection as it is over it; in the others it stands in
 * the document right behind the piece the selection has reached.
 *
 * The technique, and part of the code, is that of `TextLayerBuilder` in pdf.js (`web/text_layer_builder.js`, Copyright 2022
 * Mozilla Foundation, Apache License 2.0), changed: a page the selection has not reached yet is filled as well.
 */

import { placeBeside, type SeenPiece } from "./place-beside.ts";

const SELECTING = "selecting";

/** The first Chromium that leaves a selection as it is over what cannot be selected, as Firefox always did. */
const CHROMIUM_STEADY = 148;

export class LayerSelection {
  readonly #stage: HTMLElement;
  /** The filling element of each layer. */
  readonly #ends = new Map<HTMLElement, HTMLElement>();
  readonly #isSteady = isSteady();
  #isPointerDown = false;
  #last: Range | undefined;
  /** Where a selection started that was started beside the text. */
  #start: Start | undefined;

  /** `stage` has the layers in it. */
  constructor(stage: HTMLElement) {
    this.#stage = stage;
    stage.addEventListener("pointerdown", (event) => {
      this.#isPointerDown = event.button === 0;
      this.#start = undefined;
    });
    stage.addEventListener("pointermove", (event) => {
      // Only now, as no selection starts on what cannot be selected; not for a finger, which scrolls.
      if (!this.#isPointerDown || event.pointerType !== "mouse") return;
      stage.classList.add(SELECTING);
      // Before the browser paints what it selected.
      if (this.#start !== undefined) requestAnimationFrame(() => this.#keepStart());
    });
    stage.addEventListener("mousedown", (event) => {
      const start = event.button === 0 ? startBeside(event) : undefined;
      if (start === undefined) return;
      // The browser has put its own start there by then.
      setTimeout(() => {
        const selection = document.getSelection();
        if (event.shiftKey) selection?.extend(start.text, start.offset);
        else {
          selection?.collapse(start.text, start.offset);
          this.#start = start;
        }
      });
    });
    for (const end of ["pointerup", "pointercancel"] as const)
      document.addEventListener(end, () => this.#letGo());
    window.addEventListener("blur", () => this.#letGo());
    document.addEventListener("selectionchange", () => this.#follow());
    document.addEventListener("copy", copyPlain);
  }

  add(layer: HTMLElement): void {
    const end = document.createElement("div");
    end.className = "end";
    layer.append(end);
    this.#ends.set(layer, end);
  }

  remove(layer: HTMLElement): void {
    this.#ends.delete(layer);
  }

  /** Chromium starts anew under the pointer when a script has moved the start. */
  #keepStart(): void {
    const start = this.#start;
    const selection = document.getSelection();
    if (start === undefined || selection === null || selection.focusNode === null) return;
    if (selection.anchorNode === start.text && selection.anchorOffset === start.offset) return;
    selection.setBaseAndExtent(start.text, start.offset, selection.focusNode, selection.focusOffset);
  }

  #letGo(): void {
    if (!this.#isPointerDown) return;
    this.#keepStart();
    this.#start = undefined;
    this.#isPointerDown = false;
    this.#last = undefined;
    this.#stage.classList.remove(SELECTING);
    if (this.#isSteady) return;
    for (const [layer, end] of this.#ends) {
      end.classList.remove("reached");
      layer.append(end);
    }
  }

  #follow(): void {
    if (!this.#isPointerDown) return;
    this.#keepStart();
    const selection = document.getSelection();
    if (this.#isSteady || selection === null || selection.rangeCount === 0) return;
    const range = selection.getRangeAt(0);
    const last = this.#last;
    // Which end of the selection moves.
    const isStart =
      last !== undefined &&
      (range.compareBoundaryPoints(Range.END_TO_END, last) === 0 ||
        range.compareBoundaryPoints(Range.START_TO_END, last) === 0);
    this.#last = range.cloneRange();
    const reached = pieceAt(range, isStart);
    const reachedLayer = reached?.closest(".textLayer");
    const moving = isStart ? range.startContainer : range.endContainer;
    for (const [layer, end] of this.#ends) {
      end.classList.add("reached");
      if (layer === reachedLayer) {
        if (isStart) reached?.before(end);
        else reached?.after(end);
        continue;
      }
      // It is over the filling element already.
      if (layer.contains(moving)) continue;
      // Beside its text a page further down is reached at its beginning, one further up at its end.
      const isBelow = range.comparePoint(layer, 0) > 0;
      if (isBelow && layer.firstChild !== end) layer.prepend(end);
      else if (!isBelow && layer.lastChild !== end) layer.append(end);
    }
  }
}

interface Start {
  readonly text: Text;
  readonly offset: number;
}

/** Pressed beside the text, a selection starts at the nearest place in it, not where the document has the layer's end. */
function startBeside({ target, clientX, clientY }: MouseEvent): Start | undefined {
  if (!(target instanceof HTMLElement)) return undefined;
  const layer = target.closest(".page")?.querySelector(".textLayer");
  if (layer === null || layer === undefined || target.closest(".textLayer span") !== null) return undefined;
  const pieces = [...layer.querySelectorAll("span")].filter(({ firstChild }) => firstChild !== null);
  const place = placeBeside(
    pieces.map((piece) => seen(piece, Number(layer.getAttribute("data-main-rotation") ?? 0))),
    clientX,
    clientY,
  );
  const text = place === undefined ? undefined : pieces[place.index]?.firstChild;
  if (place === undefined || !(text instanceof Text)) return undefined;
  return { text, offset: place.isAfter ? text.length : 0 };
}

function seen(piece: HTMLElement, turn: number): SeenPiece {
  const { left, right, top, bottom } = piece.getBoundingClientRect();
  // As pdf.js writes them: turned against the page in degrees.
  const own = Number.parseFloat(piece.style.getPropertyValue("--rotate")) || 0;
  return { left, right, top, bottom, turn: turn + own, isRtl: piece.dir === "rtl" };
}

function isSteady(): boolean {
  // Only Firefox has the prefix.
  if (CSS.supports("-moz-user-select", "none")) return true;
  return Number(/Chrome\/(\d+)/.exec(navigator.userAgent)?.[1] ?? 0) >= CHROMIUM_STEADY;
}

/** Copies the text only: with its styles it would be pasted transparent. */
function copyPlain(event: ClipboardEvent): void {
  const selection = document.getSelection();
  if (selection === null || selection.isCollapsed || event.target instanceof HTMLInputElement) return;
  event.clipboardData?.setData("text/plain", selection.toString());
  event.preventDefault();
}

/** The piece of text at the end of a range that moves. */
function pieceAt(range: Range, isStart: boolean): HTMLElement | undefined {
  let node: Node | null = isStart ? range.startContainer : range.endContainer;
  // At the very beginning of a piece it is the one before that was reached.
  if (!isStart && range.endOffset === 0) {
    do {
      while (node !== null && node.previousSibling === null) node = node.parentNode;
      node = node?.previousSibling ?? null;
    } while (node !== null && node.childNodes.length === 0);
  }
  if (node instanceof Text) node = node.parentNode;
  return node instanceof HTMLElement && node.parentElement?.closest(".textLayer") ? node : undefined;
}
