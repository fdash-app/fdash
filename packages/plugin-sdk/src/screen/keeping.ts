import {
  REMEMBERED_MAX_BYTES,
  type ScreenCall,
  type ScreenOpening,
  VIEW_STATE_MAX_BYTES,
} from "@fdash-app/contracts";
import { messageOf } from "./handler-runs.ts";
import { type Changed, KeptStates } from "./kept-states.ts";
import type { UiCalls, WithoutId } from "./ui-calls.ts";

type KeepingCall = WithoutId<Extract<ScreenCall, { name: "saveState" | "remember" }>>;

interface KeepingDeps {
  readonly log: (level: "error", what: string, error: unknown) => void;
  /** fdash answered, and `problem` is another one now. */
  readonly onProblem: () => void;
}

/** Hands on to fdash what it keeps for the screen, and knows why that does not work, as long as that is so. */
export class Keeping {
  readonly saved: KeptStates;
  readonly remembered: KeptStates;
  readonly #calls: UiCalls;
  readonly #deps: KeepingDeps;

  constructor(opening: Pick<ScreenOpening, "state" | "remembered">, calls: UiCalls, deps: KeepingDeps) {
    this.saved = new KeptStates("savedState", opening.state, VIEW_STATE_MAX_BYTES);
    this.remembered = new KeptStates("remembered", opening.remembered, REMEMBERED_MAX_BYTES);
    this.#calls = calls;
    this.#deps = deps;
  }

  /** Why something is not kept, for the user. */
  get problem(): string | undefined {
    const problems = [this.saved, this.remembered].flatMap(({ problem }) => problem ?? []);
    return problems.length === 0 ? undefined : problems.join("\n");
  }

  /** Where the user is. Answers whether `problem` is another one now. */
  save(): boolean {
    return this.#keep(this.saved, ({ all }) => ({ name: "saveState", state: all }), false);
  }

  /** How the user likes the screen; the drawing that shows it takes it along. Answers whether `problem` is another one now. */
  remember(): boolean {
    const callOf = ({ all, changes }: Changed): KeepingCall => ({
      name: "remember",
      values: changes,
      names: Object.keys(all),
    });
    return this.#keep(this.remembered, callOf, true);
  }

  /** Whether a state shows its beginning in place of what was kept since the last time, or what was kept again. */
  haveMoved(): boolean {
    const all = [this.saved.haveMoved(), this.remembered.haveMoved()];
    return all.includes(true);
  }

  #keep(states: KeptStates, callOf: (changed: Changed) => KeepingCall, isAlongside: boolean): boolean {
    const before = states.problem;
    const changed = states.changed();
    if (changed !== undefined)
      this.#calls.call(callOf(changed), isAlongside).then(
        () => {
          if (states.accept()) this.#deps.onProblem();
        },
        (error: unknown) => {
          this.#tell(states, error);
          states.refuse(changed, messageOf(error));
          this.#deps.onProblem();
        },
      );
    if (states.problem !== undefined && before === undefined) this.#tell(states, new Error(states.problem));
    return states.problem !== before;
  }

  #tell(states: KeptStates, error: unknown): void {
    this.#deps.log("error", `The ${states.name} was not saved`, error);
  }
}
