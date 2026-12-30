/** What becomes of a text when its page goes away: what can still be sent, and whether that is enough. */
import { discard } from "./discard.ts";
import type { ChangedTextDeps } from "./ports.ts";
import type { SaveWanted } from "./save-wanted.ts";
import type { TextInHand } from "./text-in-hand.ts";
import type { TextSender } from "./text-sender.ts";
import type { TextStanding } from "./text-standing.ts";

/** The letters of all requests that go on without their page; the browser takes no more. */
export const LEAVE_LETTERS = 19_000;

export class Leaving {
  readonly #deps: ChangedTextDeps;
  readonly #hand: TextInHand;
  readonly #now: TextStanding;
  readonly #save: SaveWanted;
  readonly #sender: TextSender;

  constructor(
    deps: ChangedTextDeps,
    text: { readonly hand: TextInHand; readonly standing: TextStanding; readonly save: SaveWanted },
    sender: TextSender,
  ) {
    [this.#deps, this.#hand, this.#now] = [deps, text.hand, text.standing];
    [this.#save, this.#sender] = [text.save, sender];
  }

  /** The letters of what `send` would send. */
  get letters(): number {
    return this.#now.isKept ? 0 : this.#hand.unsentSize;
  }

  /**
   * Whether the page would take something with it. `isSettled`: the core was reached, and nothing but steps is asked of it or still to be
   * understood. Anything else may be the end of what is kept, as a save is when it ends just then, or another view that has the text.
   */
  isAtRisk(isSettled: boolean): boolean {
    const now = this.#now;
    if (now.isKept) return false;
    // Whether the core takes the first steps is known only once it did: the file may be another one by now.
    if (now.kept === undefined || now.isLacking || !now.canSend) return true;
    // The core will refuse too many steps, and one in the place of all goes only once it did.
    return !isSettled || this.#save.isBusy || this.#hand.isTooMuch || this.letters > LEAVE_LETTERS;
  }

  /** Sends what is not kept if it has at most so many letters, and answers how many it had. */
  send(room: number): number {
    const { isUnsaved, canSend } = this.#now;
    if (!isUnsaved || !canSend || !this.#hand.hasUnsent || this.#hand.unsentSize > room) return 0;
    // The steps of a request under way go once more: the core passes over what it has.
    void this.#sender.send({ outlivesPage: true });
    return this.#hand.unsentSize;
  }

  /** Everything was undone: nobody is to be asked about it another time. */
  dropUnchanged(): void {
    const { kept, state, isUnsaved } = this.#now;
    if (state !== "editing" || kept === undefined || isUnsaved || this.#save.isBusy) return;
    void discard(this.#deps.client, kept, { outlivesPage: true });
  }
}
