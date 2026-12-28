import type { TextSpanDto } from "@fdash-app/contracts";
import { isEndLost, selectRange } from "@fdash-app/ui-kit";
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
  /** What the logic selects is in the document already. */
  #isKept = false;

  constructor(lines: Pick<TextLines, "root" | "selected" | "rangeOf">) {
    this.#lines = lines;
  }

  /** What the logic selected is selected in the document; what the user selected there stays as it is. */
  show(selected: TextSpanDto | null, isChanged: boolean): void {
    if (isEndLost(this.#lines.root.ownerDocument)) return;
    if (same(selected, this.#selected) && !(isChanged && selected !== null)) return;
    this.#selected = selected;
    const now = this.#lines.selected() ?? null;
    if (this.#isKept || same(selected, now)) return;
    const selection = this.#lines.root.ownerDocument.getSelection();
    if (selected === null) {
      selection?.removeAllRanges();
      return;
    }
    const range = this.#lines.rangeOf(selected);
    if (range === undefined || selection === null) return;
    selectRange(selection, range);
    this.#readBack = this.#lines.selected() ?? null;
  }

  /**
   * What the logic selects now is what the user selected in the document, where it stays as it is: a phone takes its handles and
   * its menu away from a selection that is set anew.
   */
  keep(select: () => void): void {
    this.#isKept = true;
    select();
    this.#isKept = false;
    this.#readBack = this.#lines.selected() ?? null;
  }

  /** What the user selected since; `undefined` when that is nothing new. */
  news(): TextSpanDto | null | undefined {
    // The logic would let go of the lines with the right end.
    if (isEndLost(this.#lines.root.ownerDocument)) return undefined;
    const now = this.#lines.selected() ?? null;
    if (same(now, this.#selected) || same(now, this.#readBack)) return undefined;
    [this.#selected, this.#readBack] = [now, now];
    return now;
  }
}
