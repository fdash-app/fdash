import type { TextSpotDto } from "@fdash-app/contracts";
import type { TextLines } from "./text-lines.ts";

/** The character at the top, and how far its row is under the top edge. */
export interface Anchor {
  readonly spot: TextSpotDto;
  readonly under: number;
  /** How far the text was scrolled then. */
  readonly scrolled: number;
}

/** Keeps the same text at the top while lines come and go around it or are divided anew. */
export class TextAnchor {
  readonly #lines: Pick<TextLines, "rowAt" | "topOf">;
  #anchor: Anchor | undefined;

  constructor(lines: Pick<TextLines, "rowAt" | "topOf">) {
    this.#lines = lines;
  }

  /** What is at the top. The same character as long as nobody scrolled, though its row may begin with another one now. */
  at(scroller: HTMLElement): Anchor | undefined {
    const { scrollTop } = scroller;
    if (this.#anchor !== undefined && Math.abs(this.#anchor.scrolled - scrollTop) < 1) return this.#anchor;
    const { top } = scroller.getBoundingClientRect();
    const spot = this.#lines.rowAt(top);
    const at = spot === undefined ? undefined : this.#lines.topOf(spot);
    this.#anchor =
      spot === undefined || at === undefined ? undefined : { spot, under: at - top, scrolled: scrollTop };
    return this.#anchor;
  }

  /** Scrolls so that this is at the top again; nothing when it is not loaded any more. */
  keep(scroller: HTMLElement, anchor: Anchor | undefined): void {
    const at = anchor === undefined ? undefined : this.#lines.topOf(anchor.spot);
    if (anchor === undefined || at === undefined) return;
    const by = at - scroller.getBoundingClientRect().top - anchor.under;
    if (Math.abs(by) >= 0.5) scroller.scrollTop += by;
    this.#anchor = { ...anchor, scrolled: scroller.scrollTop };
  }

  /** The text is in the document again, where the browser kept nothing of how far it was scrolled. */
  returned(scroller: HTMLElement): Anchor | undefined {
    if (this.#anchor !== undefined) this.#anchor = { ...this.#anchor, scrolled: scroller.scrollTop };
    return this.#anchor;
  }

  forget(): void {
    this.#anchor = undefined;
  }
}
