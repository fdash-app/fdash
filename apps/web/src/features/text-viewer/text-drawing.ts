/**
 * An open text in the document. The text logic says which lines are loaded and what is to be seen; the browser wraps and
 * scrolls them, and which bytes are seen goes back. It stays as long as the text is open, also while its tab is not shown.
 */

import type { TextShowDto, TextSpanDto, TextViewDto } from "@fdash-app/contracts";
import { type Anchor, TextAnchor } from "../../infrastructure/text-logic/text-anchor.ts";
import { TextLines } from "../../infrastructure/text-logic/text-lines.ts";
import { mark } from "../../infrastructure/text-logic/text-marks.ts";
import { TextSelected } from "../../infrastructure/text-logic/text-selected.ts";
import { onWindowSignal } from "../../infrastructure/window-signals.ts";
import type { TextSession, TextSessionOwner } from "./text-session.ts";

/** About as far as browsers go. */
const ROWS_OF_ARROW = 2;
/** The key by which the logic selects all of the file, whatever is loaded. */
const SELECT_ALL = "Ctrl+A";

export class TextDrawing {
  readonly #session: TextSession;
  readonly #lines = new TextLines();
  readonly #anchor = new TextAnchor(this.#lines);
  readonly #selected = new TextSelected(this.#lines);
  readonly #listeners = new Set<() => void>();
  #scroller: HTMLElement | undefined;
  #left = 0;
  /** What the rows depend on. */
  #fit = "";
  #told = "";
  #marked = "";
  #isSelectingAll = false;

  constructor(session: TextSession) {
    this.#session = session;
  }

  /** The user sees it now, or would in a window that is not hidden. */
  get isShown(): boolean {
    return this.#scroller !== undefined;
  }

  /** Shows the text in an element that scrolls, until what this answers is called. */
  attach(scroller: HTMLElement, owner: TextSessionOwner): () => void {
    this.#scroller = scroller;
    scroller.append(this.#lines.root);
    const anchor = this.#anchor.returned(scroller);
    if (!this.#fitted(this.#session.view(), anchor)) this.#anchor.keep(scroller, anchor);
    scroller.scrollLeft = this.#left;
    const rested = () => this.#session.rest();
    const unsubscribe = this.#session.subscribe(() => this.#draw(this.#session.view()));
    if (!this.#selected.returned()) this.#session.tell({ tell: "selected", span: null });
    this.#session.resume(owner, () => this.tellSelected());
    // In a window nobody sees nothing goes on, nor is a file followed.
    const unwatch = onWindowSignal((signal) => {
      if (signal === "hidden") this.#session.rest();
      if (signal === "shown") this.#session.resume(owner);
    });
    addEventListener("pagehide", rested);
    const resized = new ResizeObserver(() => {
      this.#fitted(this.#session.view());
      this.#tellSeen();
    });
    resized.observe(scroller);
    return () => {
      resized.disconnect();
      unwatch();
      removeEventListener("pagehide", rested);
      unsubscribe();
      rested();
      this.#lines.root.remove();
      this.#scroller = undefined;
      mark("found", this, []);
      mark("current", this, []);
      this.#marked = "";
    };
  }

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  /** How far the text is scrolled across, from 0 to 1; `null` when all of it is seen. */
  readonly across = (): number | null => {
    if (this.#scroller === undefined) return null;
    const { scrollLeft, scrollWidth, clientWidth } = this.#scroller;
    return scrollWidth - clientWidth < 1 ? null : scrollLeft / (scrollWidth - clientWidth);
  };

  scrollAcross(position: number): void {
    const scroller = this.#scroller;
    if (scroller !== undefined)
      scroller.scrollLeft = position * (scroller.scrollWidth - scroller.clientWidth);
  }

  page(isAcross: boolean, isForward: boolean): void {
    const scroller = this.#scroller;
    if (scroller === undefined) return;
    const way = isForward ? 1 : -1;
    if (isAcross) scroller.scrollLeft += way * scroller.clientWidth;
    else scroller.scrollTop += way * Math.max(this.#lines.row, scroller.clientHeight - this.#lines.row);
  }

  /** Scrolls for a key as the browser does when the text has the focus. */
  scrollBy(chord: string): void {
    const step = ROWS_OF_ARROW * this.#lines.row;
    if (chord === "ArrowUp") this.#scroller?.scrollBy({ top: -step });
    else if (chord === "ArrowDown") this.#scroller?.scrollBy({ top: step });
    else if (chord === "ArrowLeft") this.#scroller?.scrollBy({ left: -step });
    else if (chord === "ArrowRight") this.#scroller?.scrollBy({ left: step });
    else this.page(false, chord === "PageDown" || chord === "Space");
  }

  /** The browser scrolled. */
  scrolled(): void {
    this.#left = this.#scroller?.scrollLeft ?? 0;
    this.#tellSeen();
    for (const listener of this.#listeners) listener();
  }

  #draw(view: TextViewDto): void {
    const scroller = this.#scroller;
    if (scroller === undefined) return;
    const anchor = this.#anchor.at(scroller);
    const { root } = this.#lines;
    root.toggleAttribute("data-begins", view.isBeginning);
    const isChanged = this.#lines.show(view.blocks, this.#session.block);
    if (!this.#fitted(view, anchor) && isChanged) this.#anchor.keep(scroller, anchor);
    if (view.show !== null) {
      this.#bringIntoView(scroller, view.show);
      this.#told = "";
    }
    this.#mark(view, isChanged);
    this.#selected.show(view.selected, isChanged);
    for (const listener of this.#listeners) listener();
    this.#tellSeen();
  }

  /** Divides the lines anew when they fit in another way, and answers whether they do. The same text stays at the top. */
  #fitted({ wordWrap, frame: { numberColumns } }: TextViewDto, before?: Anchor): boolean {
    const scroller = this.#scroller;
    if (scroller === undefined) return false;
    const { root } = this.#lines;
    const { fontFamily, fontSize, lineHeight } = getComputedStyle(root);
    const fit = [wordWrap, numberColumns, scroller.clientWidth, fontFamily, fontSize, lineHeight].join();
    if (fit === this.#fit) return false;
    this.#fit = fit;
    const anchor = before ?? this.#anchor.at(scroller);
    const { scrollTop, scrollHeight, clientHeight } = scroller;
    const isAtEnd = scrollTop > 0 && scrollHeight - clientHeight - scrollTop < 1;
    root.toggleAttribute("data-wraps", wordWrap);
    root.toggleAttribute("data-numbers", numberColumns > 0);
    root.style.setProperty("--numbers", `${String(numberColumns)}ch`);
    this.#lines.measure();
    if (isAtEnd) scroller.scrollTop = scroller.scrollHeight;
    else this.#anchor.keep(scroller, anchor);
    return true;
  }

  #bringIntoView(scroller: HTMLElement, { place, isAcross, fraction, isSeenEnough }: TextShowDto): void {
    if (place === null) return;
    const spot = place.from;
    const box = scroller.getBoundingClientRect();
    const height = scroller.clientHeight;
    const below = (this.#lines.topOf(spot) ?? box.top) - box.top;
    // The last row may be cut by the edge.
    if (!isSeenEnough || below < 0 || below > height * 0.9) {
      if (fraction >= 1) scroller.scrollTop = scroller.scrollHeight;
      else if (this.#lines.isFirst(spot)) scroller.scrollTop = 0;
      else scroller.scrollTop += below - fraction * height;
      this.#anchor.forget();
    }
    const wanted = isAcross ? this.#lines.rangeOf(place)?.getClientRects()[0] : undefined;
    if (wanted === undefined) return;
    const { paddingLeft } = getComputedStyle(this.#lines.root.querySelector("div > div") ?? this.#lines.root);
    const from = box.left + (Number.parseFloat(paddingLeft) || 0);
    const width = box.left + scroller.clientWidth - from;
    if (wanted.left >= from && wanted.right <= from + width) return;
    scroller.scrollLeft += wanted.left - from - Math.min(width * fraction, Math.max(0, width - wanted.width));
  }

  /** Says which text is seen, when it is another one than before. */
  #tellSeen(): void {
    const scroller = this.#scroller;
    if (scroller === undefined) return;
    const from = this.#anchor.at(scroller)?.spot;
    const to = this.#lines.rowAt(scroller.getBoundingClientRect().top + scroller.clientHeight);
    if (from === undefined || to === undefined) return;
    const told = JSON.stringify([from, to]);
    if (told === this.#told) return;
    this.#told = told;
    this.#session.tell({ tell: "seen", span: { from, to } });
  }

  #mark({ current, found }: TextViewDto, isChanged: boolean): void {
    const key = JSON.stringify([current, found]);
    if (key === this.#marked && !isChanged) return;
    this.#marked = key;
    const rangesOf = (spans: readonly TextSpanDto[]) =>
      spans.flatMap((span) => this.#lines.rangeOf(span) ?? []);
    mark("found", this, rangesOf(found));
    mark("current", this, rangesOf(current === null ? [] : [current]));
  }

  /** The browser begins a selection: of all there is, or one the user makes. It tells of it once it is made. */
  selecting(isAll: boolean): void {
    this.#isSelectingAll = isAll;
  }

  /** What the user selected since goes to the logic. */
  tellSelected(): void {
    // The browser may tell nothing of its command, when all was selected already: what comes next can be another selection.
    const isAll = this.#isSelectingAll && this.#lines.isAllSelected();
    this.#isSelectingAll = false;
    if (isAll) {
      this.#selected.keep(() => this.#session.key(SELECT_ALL));
      return;
    }
    const span = this.#selected.news();
    if (span !== undefined) this.#session.tell({ tell: "selected", span });
  }
}
