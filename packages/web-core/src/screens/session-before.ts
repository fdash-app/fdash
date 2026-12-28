import type { Left } from "./carried.ts";
import { elementOf, type ScreenDescription } from "./description.ts";
import type { ScreenNews } from "./notices.ts";
import type { Unnumbered } from "./outbox.ts";
import { placeOfTyped } from "./steps-ahead.ts";
import type { TypedTexts } from "./typed-texts.ts";
import { isRowGoneTo, type Unstored } from "./unstored.ts";
import type { UntilAnswered } from "./until-answered.ts";

interface Told {
  readonly note: (news: ScreenNews) => number;
  readonly drop: (n: number) => void;
  readonly step: (message: Unnumbered) => number;
}

/**
 * What was typed in a session that ended before its plugin answered (a crash, a computer that slept). Each text goes back into its
 * field once; one whose field is not there is told, and goes back when the field appears before the user goes on.
 */
export class SessionBefore {
  readonly #texts: TypedTexts;
  readonly #waiting: UntilAnswered;
  readonly #told: Told;
  #left: readonly { readonly one: Unstored; readonly notice?: number }[] = [];
  #borders: ReadonlyMap<string, number> = new Map();

  constructor(texts: TypedTexts, waiting: UntilAnswered, told: Told) {
    this.#waiting = waiting;
    this.#texts = texts;
    this.#told = told;
  }

  take(before: Left): void {
    this.#left = before.unstored().map((one) => ({ one }));
    this.#borders = before.borders?.() ?? this.#borders;
  }

  /** The user goes on: what is not back by now stays with its notice. */
  isOver(): void {
    this.#left = [];
    this.#borders = new Map();
  }

  putBack(screen: ScreenDescription): void {
    if (screen.version === 0) return;
    // One that is not there again is nothing to tell of.
    for (const [id, at] of this.#borders)
      if (elementOf(screen, id, "splitter")?.value !== undefined)
        this.#waiting.putBack(id, at, screen.version, this.#told.step);
    this.#borders = new Map();
    this.#left = this.#left.flatMap(({ one, notice }) => {
      if (one.mayReturn && this.#hasPlace(screen, one)) {
        if (notice !== undefined) this.#told.drop(notice);
        return [];
      }
      const { label, draft } = one;
      const { problem } = draft;
      const text = String(draft.value);
      return [{ one, notice: notice ?? this.#told.note({ kind: "notStored", label, text, problem }) }];
    });
  }

  #hasPlace(screen: ScreenDescription, one: Unstored): boolean {
    if (one.ahead === undefined) return this.#texts.putBack(screen, one);
    // Without a row to look for, nobody knows whether these details are the right ones.
    if (!isRowGoneTo(one.ahead.goneTo)) return false;
    const found = placeOfTyped(one.ahead, screen, this.#texts.drafts);
    if (found === undefined) return false;
    this.#texts.typeInField(screen, found.id, found.draft.value, found.draft);
    return true;
  }
}
