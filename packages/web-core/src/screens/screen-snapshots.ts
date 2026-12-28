import type { ScreenPhase, ScreenSnapshot } from "./screen-phase.ts";

/** What a screen shows now, for whoever draws it. */
export class ScreenSnapshots {
  readonly #listeners = new Set<() => void>();
  #current: ScreenSnapshot = { phase: { kind: "opening" }, view: undefined };

  get current(): ScreenSnapshot {
    return this.#current;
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
}
