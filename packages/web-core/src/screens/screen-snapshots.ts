import type { ErrorBody } from "@fdash-app/contracts";
import type { ScreenPhase, ScreenSnapshot } from "./screen-phase.ts";

/** What a screen shows now, for whoever draws it. */
export class ScreenSnapshots {
  readonly #listeners = new Set<() => void>();
  #current: ScreenSnapshot = { phase: { kind: "opening" }, view: undefined, isReached: true };

  get current(): ScreenSnapshot {
    return this.#current;
  }

  /** The plugin hears nothing, but may again: what was drawn stays, and what fdash does itself goes on. */
  get isAway(): boolean {
    return this.#current.phase.kind === "opening" || this.#current.phase.kind === "ended";
  }

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  tell(changed: Partial<ScreenSnapshot>): void {
    this.#current = { ...this.#current, ...changed };
    for (const listener of this.#listeners) listener();
  }

  /** What was drawn stays. */
  enter(phase: ScreenPhase): void {
    this.tell({ phase });
  }

  /** It could not go on. Whether it remembers something is known a little later. */
  end(error: ErrorBody | undefined, hasState: boolean, remembers: Promise<boolean>): void {
    const ended = { kind: "ended", error, mayBeginAnew: hasState } as const;
    this.enter(ended);
    void remembers.then((isAny) => {
      if (isAny && this.#current.phase === ended) this.enter({ ...ended, mayBeginAnew: true });
    });
  }
}
