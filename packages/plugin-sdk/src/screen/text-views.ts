import type { ScreenMessage } from "@fdash-app/contracts";
import { drawing, type InnerView, innerView, type TextView } from "./text-view.ts";
import type { UiCalls } from "./ui-calls.ts";

/** The views of texts that a screen shows. */
export class TextViews {
  readonly #calls: UiCalls;
  readonly #onAct: () => void;
  /** Counted in the order they were shown first, so an opened again screen gives the same view the same number. */
  readonly #numbers = new WeakMap<TextView, number>();
  #count = 0;
  #shown = new Map<number, InnerView>();

  /** `onAct`: the author did something with a view that waits to be sent. */
  constructor(calls: UiCalls, onAct: () => void) {
    this.#calls = calls;
    this.#onAct = onAct;
  }

  readonly numberOf = (view: TextView): number => {
    const known = this.#numbers.get(view);
    if (known !== undefined) return known;
    this.#count += 1;
    this.#numbers.set(view, this.#count);
    innerView(view).onAct = this.#onAct;
    return this.#count;
  };

  /** Runs the author's view, in which no view of a text is made. */
  readonly drawing = drawing;

  /** These are on the screen that is told next; what waited for them goes with it. */
  drawn(views: Iterable<TextView>): void {
    this.#shown = new Map();
    for (const view of views) {
      const number = this.numberOf(view);
      const own = innerView(view);
      this.#shown.set(number, own);
      for (const { act, answer } of own.take())
        answer(this.#calls.call({ name: "textView", view: number, act }, true));
    }
  }

  heard({ view, news, problem }: Extract<ScreenMessage, { type: "textView" }>): void {
    this.#shown.get(view)?.hear(news, problem);
  }
}
