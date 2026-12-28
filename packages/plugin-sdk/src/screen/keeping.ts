import {
  REMEMBERED_MAX_BYTES,
  type ScreenCall,
  type ScreenOpening,
  VIEW_STATE_MAX_BYTES,
} from "@fdash-app/contracts";
import { messageOf } from "./handler-runs.ts";
import { KeptStates } from "./kept-states.ts";
import type { UiCalls, WithoutId } from "./ui-calls.ts";

type KeepingCall = WithoutId<Extract<ScreenCall, { name: "saveState" | "remember" }>>;
type Changed = NonNullable<ReturnType<KeptStates["changed"]>>;

/** Hands on to fdash what it keeps for the screen, and knows why that does not work, as long as that is so. */
export class Keeping {
  readonly saved: KeptStates;
  readonly remembered: KeptStates;
  readonly #calls: UiCalls;
  readonly #log: (level: "warn" | "error", what: string, error: unknown) => void;
  readonly #problems = new Map<KeptStates, string>();

  constructor(
    opening: Pick<ScreenOpening, "state" | "remembered">,
    calls: UiCalls,
    log: (level: "warn" | "error", what: string, error: unknown) => void,
  ) {
    this.saved = new KeptStates("savedState", opening.state, VIEW_STATE_MAX_BYTES);
    this.remembered = new KeptStates("remembered", opening.remembered, REMEMBERED_MAX_BYTES);
    this.#calls = calls;
    this.#log = log;
  }

  /** Why something is not kept, for the user. */
  get problem(): string | undefined {
    return this.#problems.size === 0 ? undefined : [...this.#problems.values()].join("\n");
  }

  /** Where the user is. Answers whether `problem` is another one now. */
  save(): boolean {
    return this.#keep(this.saved, ({ all }) => ({ name: "saveState", state: all }), false);
  }

  /** How the user likes the screen; the drawing that shows it takes it along. Answers whether `problem` is another one now. */
  remember(): boolean {
    return this.#keep(this.remembered, ({ changes }) => ({ name: "remember", values: changes }), true);
  }

  #keep(states: KeptStates, callOf: (changed: Changed) => KeepingCall, isAlongside: boolean): boolean {
    const what = `The ${states.name} was not saved`;
    const before = this.#problems.get(states);
    this.#problems.delete(states);
    try {
      const changed = states.changed();
      if (changed !== undefined)
        this.#calls
          .call(callOf(changed), isAlongside)
          .catch((error: unknown) => this.#log("warn", what, error));
    } catch (error) {
      this.#problems.set(states, messageOf(error));
      if (before === undefined) this.#log("error", what, error);
    }
    return this.#problems.get(states) !== before;
  }
}
