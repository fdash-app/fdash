import type { TextSpanDto } from "@fdash-app/contracts";
import type { TextLines } from "./text-lines.ts";

const same = (one: TextSpanDto | null, other: TextSpanDto | null) =>
  JSON.stringify(one) === JSON.stringify(other);

/** The selection of the document and that of the logic: each follows the other, and neither answers its own echo. */
export class TextSelected {
  readonly #lines: Pick<TextLines, "root" | "selected" | "rangeOf">;
  /** The selection as it is in the document, as far as it is known here. */
  #selected: TextSpanDto | null = null;
  /** The same as the browser gives it back, which may name the ends in another way. */
  #readBack: TextSpanDto | null = null;

  constructor(lines: Pick<TextLines, "root" | "selected" | "rangeOf">) {
    this.#lines = lines;
  }

  /** What the logic selected is selected in the document; what the user selected there stays as it is. */
  show(selected: TextSpanDto | null, isChanged: boolean): void {
    if (same(selected, this.#selected) && !(isChanged && selected !== null)) return;
    this.#selected = selected;
    const now = this.#lines.selected() ?? null;
    if (same(selected, now)) return;
    const selection = this.#lines.root.ownerDocument.getSelection();
    if (selected === null) {
      selection?.removeAllRanges();
      return;
    }
    const range = this.#lines.rangeOf(selected);
    if (range === undefined || selection === null) return;
    selection.setBaseAndExtent(range.startContainer, range.startOffset, range.endContainer, range.endOffset);
    this.#readBack = this.#lines.selected() ?? null;
  }

  /** What the user selected since; `undefined` when that is nothing new. */
  news(): TextSpanDto | null | undefined {
    const now = this.#lines.selected() ?? null;
    if (same(now, this.#selected) || same(now, this.#readBack)) return undefined;
    [this.#selected, this.#readBack] = [now, now];
    return now;
  }
}
