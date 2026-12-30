/** When something that did not work is tried again, and when it never will. */
import type { Refusal } from "./core-answers.ts";
import type { Asked } from "./core-news.ts";
import { Pause } from "./pause.ts";
import type { Outcome } from "./text-tasks.ts";

/** How long to wait before something is tried again, at first and at most. */
const AWAY = [1_000, 15_000] as const;
const LATER = [200, 1_000] as const;
/** So many refusals in a row are no coincidence. */
const MOST_REFUSALS = 5;

const kindOf = (asked: Asked) => (asked === "task" ? "task" : "text");

type Came =
  | { readonly is: "done" | "away" | "later" }
  /** `isHopeless`: refused too often. */
  | { readonly is: "refused"; readonly refusal: Refusal; readonly isHopeless: boolean };

export class Tries {
  readonly #pause: Pause;
  /** Of steps and saves, and of everything else, since one of them worked. */
  readonly #refusals = { text: 0, task: 0 };
  /** The core was not reached. */
  #isAway = false;

  constructor(schedule: (ms: number, run: () => void) => () => void, again: () => void) {
    this.#pause = new Pause(schedule, again);
  }

  get isWaiting(): boolean {
    return this.#pause.isOn;
  }

  get isAway(): boolean {
    return this.#isAway;
  }

  /** Once is nothing: the line comes back before anybody has read that. */
  get isAwayForLong(): boolean {
    return this.#isAway && this.#pause.tries > 1;
  }

  /** What comes of a request. */
  came(outcome: Outcome, asked: Asked): Came {
    this.#isAway = outcome?.is === "away";
    const kind = kindOf(asked);
    if (outcome === undefined) {
      this.#pause.reset();
      this.#refusals[kind] = 0;
      return { is: "done" };
    }
    if (outcome.is === "away") {
      this.#pause.begin(...AWAY);
      return { is: "away" };
    }
    if (outcome.is === "later" || outcome.is === "saving") {
      this.#pause.begin(...LATER);
      return { is: "later" };
    }
    this.#refusals[kind] += 1;
    return { is: "refused", refusal: outcome, isHopeless: this.#refusals[kind] > MOST_REFUSALS };
  }

  /** The user wants it once more: what was refused before does not count. */
  forgive(asked: Asked): void {
    this.#refusals[kindOf(asked)] = 0;
  }

  /** Tries at once. */
  now(): void {
    this.#pause.end();
  }

  stop(): void {
    this.#pause.stop();
  }
}
