/** Waits before something is tried once more, longer each time in a row. */
export class Pause {
  readonly #schedule: (ms: number, run: () => void) => () => void;
  readonly #over: () => void;
  #cancel: (() => void) | undefined;
  #tries = 0;

  constructor(schedule: (ms: number, run: () => void) => () => void, over: () => void) {
    this.#schedule = schedule;
    this.#over = over;
  }

  get isOn(): boolean {
    return this.#cancel !== undefined;
  }

  /** How often in a row it was waited for. */
  get tries(): number {
    return this.#tries;
  }

  begin(first: number, most: number): void {
    this.#cancel?.();
    const wait = Math.min(first * 2 ** this.#tries, most);
    this.#tries += 1;
    this.#cancel = this.#schedule(wait, () => this.end());
  }

  /** Tries at once. */
  end(): void {
    if (this.#cancel === undefined) return;
    this.#cancel();
    this.#cancel = undefined;
    this.#over();
  }

  /** It worked. */
  reset(): void {
    this.#tries = 0;
  }

  stop(): void {
    this.#cancel?.();
    this.#cancel = undefined;
  }
}
