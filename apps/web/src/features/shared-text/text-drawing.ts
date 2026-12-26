/**
 * An open text in the document. The shared logic says which lines are loaded and what is to be seen; the browser wraps and
 * scrolls them, and which bytes are seen goes back. It stays as long as the text is open, also while its tab is not shown.
 */

import type { ShowView, Spots, TextView } from "../../infrastructure/text-logic/text-view.ts";
import { mark } from "./text-marks.ts";
import { type Spot, TextLines } from "./text-lines.ts";
import type { TextSession } from "./text-session.ts";

const same = (one: Spots | null | undefined, other: Spots | null | undefined) =>
  String(one ?? "") === String(other ?? "");

/** The character at the top, and how far its row is under the top edge. */
interface Anchor {
  readonly spot: Spot;
  readonly under: number;
  /** How far the text was scrolled then. */
  readonly scrolled: number;
}

export class TextDrawing {
  readonly #session: TextSession;
  readonly #lines: TextLines;
  readonly #listeners = new Set<() => void>();
  #scroller: HTMLElement | undefined;
  #anchor: Anchor | undefined;
  #left = 0;
  /** What the rows depend on. */
  #fit = "";
  #told = "";
  /** The selection as it is in the document, as far as this drawing knows. */
  #selected: Spots | null = null;
  /** The same as the browser gives it back, which may name the ends in another way. */
  #readBack: Spots | null = null;
  #marked = "";

  constructor(document: Document, session: TextSession) {
    this.#session = session;
    this.#lines = new TextLines(document);
  }

  /** Shows the text in an element that scrolls, until what this answers is called. */
  attach(scroller: HTMLElement): () => void {
    this.#scroller = scroller;
    scroller.append(this.#lines.root);
    // The browser kept nothing of an element that was away.
    if (this.#anchor !== undefined) this.#anchor = { ...this.#anchor, scrolled: scroller.scrollTop };
    this.#fitted(this.#session.view());
    scroller.scrollLeft = this.#left;
    const unsubscribe = this.#session.subscribe(() => this.#draw(this.#session.view()));
    this.#session.resume();
    const resized = new ResizeObserver(() => {
      this.#fitted(this.#session.view());
      this.#tellSeen();
    });
    resized.observe(scroller);
    return () => {
      resized.disconnect();
      unsubscribe();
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
    if (scroller !== undefined) scroller.scrollLeft = position * (scroller.scrollWidth - scroller.clientWidth);
  }

  page(isAcross: boolean, isForward: boolean): void {
    const scroller = this.#scroller;
    if (scroller === undefined) return;
    const way = isForward ? 1 : -1;
    if (isAcross) scroller.scrollLeft += way * scroller.clientWidth;
    else scroller.scrollTop += way * Math.max(this.#lines.row, scroller.clientHeight - this.#lines.row);
  }

  /** The browser scrolled. */
  scrolled(): void {
    this.#left = this.#scroller?.scrollLeft ?? 0;
    this.#tellSeen();
    for (const listener of this.#listeners) listener();
  }

  #draw(view: TextView): void {
    const scroller = this.#scroller;
    if (scroller === undefined) return;
    const anchor = this.#anchored(scroller);
    const { root } = this.#lines;
    root.toggleAttribute("data-begins", view.isBeginning);
    const isChanged = this.#lines.show(view.blocks, this.#session.logic.block);
    if (!this.#fitted(view, anchor) && isChanged) this.#keep(scroller, anchor);
    if (view.show !== null) {
      this.#bringIntoView(scroller, view.show);
      this.#told = "";
    }
    this.#mark(view, isChanged);
    this.#select(view.selected, isChanged);
    for (const listener of this.#listeners) listener();
    this.#tellSeen();
  }

  /** Divides the lines anew when they fit in another way, and answers whether they do. The same text stays at the top. */
  #fitted({ wordWrap, numberColumns }: TextView, before?: Anchor): boolean {
    const scroller = this.#scroller;
    if (scroller === undefined) return false;
    const { root } = this.#lines;
    const { fontFamily, fontSize, lineHeight } = getComputedStyle(root);
    const fit = [wordWrap, numberColumns, scroller.clientWidth, fontFamily, fontSize, lineHeight].join();
    if (fit === this.#fit) return false;
    this.#fit = fit;
    const anchor = before ?? this.#anchored(scroller);
    const { scrollTop, scrollHeight, clientHeight } = scroller;
    const isAtEnd = scrollTop > 0 && scrollHeight - clientHeight - scrollTop < 1;
    root.toggleAttribute("data-wraps", wordWrap);
    root.toggleAttribute("data-numbers", numberColumns > 0);
    root.style.setProperty("--numbers", `${String(numberColumns)}ch`);
    this.#lines.measure();
    if (isAtEnd) scroller.scrollTop = scroller.scrollHeight;
    else this.#keep(scroller, anchor);
    return true;
  }

  /** The same character as long as nobody scrolled, though its row may begin with another one meanwhile. */
  #anchored(scroller: HTMLElement): Anchor | undefined {
    const { scrollTop } = scroller;
    if (this.#anchor !== undefined && Math.abs(this.#anchor.scrolled - scrollTop) < 1) return this.#anchor;
    const { top } = scroller.getBoundingClientRect();
    const spot = this.#lines.rowAt(top);
    const at = spot === undefined ? undefined : this.#lines.topOf(spot);
    this.#anchor =
      spot === undefined || at === undefined ? undefined : { spot, under: at - top, scrolled: scrollTop };
    return this.#anchor;
  }

  #keep(scroller: HTMLElement, anchor: Anchor | undefined): void {
    const at = anchor === undefined ? undefined : this.#lines.topOf(anchor.spot);
    if (anchor === undefined || at === undefined) return;
    const by = at - scroller.getBoundingClientRect().top - anchor.under;
    if (Math.abs(by) >= 0.5) scroller.scrollTop += by;
    this.#anchor = { ...anchor, scrolled: scroller.scrollTop };
  }

  #bringIntoView(scroller: HTMLElement, { place, isAcross, fraction, isSeenEnough }: ShowView): void {
    if (place === null) return;
    const [block, line, unit] = place;
    const spot: Spot = [block, line, unit];
    const box = scroller.getBoundingClientRect();
    const height = scroller.clientHeight;
    const below = (this.#lines.topOf(spot) ?? box.top) - box.top;
    // The last row may be cut by the edge.
    if (!isSeenEnough || below < 0 || below > height * 0.9) {
      if (fraction >= 1) scroller.scrollTop = scroller.scrollHeight;
      else if (this.#lines.isFirst(spot)) scroller.scrollTop = 0;
      else scroller.scrollTop += below - fraction * height;
      const under = (this.#lines.topOf(spot) ?? box.top) - box.top;
      this.#anchor = under > -1 && under < 1 ? { spot, under, scrolled: scroller.scrollTop } : undefined;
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
    const anchor = this.#anchored(scroller);
    const end = this.#lines.rowAt(scroller.getBoundingClientRect().top + scroller.clientHeight);
    if (anchor === undefined || end === undefined) return;
    const seen: Spots = [...anchor.spot, ...end];
    if (String(seen) === this.#told) return;
    this.#told = String(seen);
    this.#session.act((logic) => logic.seen(seen));
  }

  #mark({ current, found }: TextView, isChanged: boolean): void {
    const key = JSON.stringify([current, found]);
    if (key === this.#marked && !isChanged) return;
    this.#marked = key;
    const rangesOf = (spots: readonly (Spots | null)[]) =>
      spots.flatMap((each) => (each === null ? [] : (this.#lines.rangeOf(each) ?? [])));
    mark("found", this, rangesOf(found));
    mark("current", this, rangesOf([current]));
  }

  /** What the logic selected is selected in the document; what the user selected there stays as it is. */
  #select(selected: Spots | null, isChanged: boolean): void {
    if (same(selected, this.#selected) && !(isChanged && selected !== null)) return;
    this.#selected = selected;
    const now = this.#lines.selected();
    if (same(selected, now)) return;
    const selection = this.#lines.root.ownerDocument.getSelection();
    if (selected === null) {
      if (now !== undefined) selection?.removeAllRanges();
      return;
    }
    const range = this.#lines.rangeOf(selected);
    if (range === undefined || selection === null) return;
    selection.setBaseAndExtent(range.startContainer, range.startOffset, range.endContainer, range.endOffset);
    this.#readBack = this.#lines.selected() ?? null;
  }

  /** What the user selected since goes to the logic. */
  tellSelected(): void {
    const now = this.#lines.selected() ?? null;
    if (same(now, this.#selected) || same(now, this.#readBack)) return;
    [this.#selected, this.#readBack] = [now, now];
    this.#session.act((logic) => (now === null ? logic.unselected() : logic.selected(now)));
  }
}
