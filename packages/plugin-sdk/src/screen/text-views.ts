import type { ScreenMessage } from "@fdash-app/contracts";
import { type AnyTextView, CANCELLED, drawing, type InnerView, innerView } from "./any-text-view.ts";
import { OvertakenError } from "./overtaken-error.ts";
import type { UiCalls } from "./ui-calls.ts";

/** The views of texts that a screen shows. */
export class TextViews {
  readonly #calls: UiCalls;
  readonly #onAct: () => void;
  /** Counted in the order they were shown first, so an opened again screen gives the same view the same number. */
  readonly #numbers = new WeakMap<AnyTextView, number>();
  #count = 0;
  #shown = new Map<number, InnerView>();
  /** Those with something that waits to be sent. */
  readonly #acting = new Set<InnerView>();
  /** Ends what was asked of fdash and has no answer. */
  readonly #asked = new Set<(why: OvertakenError) => void>();

  /** `onAct`: the author did something with a view that waits to be sent. */
  constructor(calls: UiCalls, onAct: () => void) {
    this.#calls = calls;
    this.#onAct = onAct;
  }

  readonly numberOf = (view: AnyTextView): number => {
    const known = this.#numbers.get(view);
    if (known !== undefined) return known;
    this.#count += 1;
    this.#numbers.set(view, this.#count);
    const own = innerView(view);
    own.listen(() => {
      this.#acting.add(own);
      this.#onAct();
    });
    return this.#count;
  };

  /** Runs the author's view, in which no view of a text is made. */
  readonly drawing = drawing;

  /** These are on the screen that is told next; what waited for them goes with it. */
  drawn(views: Iterable<AnyTextView>): void {
    this.#shown = new Map();
    for (const view of views) {
      const number = this.numberOf(view);
      const own = innerView(view);
      this.#shown.set(number, own);
      this.#acting.delete(own);
      for (const { act, answer } of own.take())
        answer(this.#untilOvertaken(this.#calls.call({ name: "textView", view: number, act }, true)));
    }
    // They were on the screen before.
    for (const own of this.#acting) own.left();
  }

  /** The viewer went to another file: what was asked of the texts before is of no matter any more, and nobody hears of it. */
  overtake(): void {
    const why = new OvertakenError("The viewer went to another file", CANCELLED);
    for (const end of this.#asked) end(why);
    for (const own of this.#acting) for (const { answer } of own.take()) answer(Promise.reject(why));
    this.#acting.clear();
  }

  #untilOvertaken(answered: Promise<unknown>): Promise<unknown> {
    return new Promise((resolve, reject) => {
      this.#asked.add(reject);
      void answered.then(resolve, reject).finally(() => this.#asked.delete(reject));
    });
  }

  heard({ view, ...heard }: Extract<ScreenMessage, { type: "textView" }>): void {
    this.#shown.get(view)?.hear(heard);
  }
}
