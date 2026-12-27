/** How long nothing moves before it counts as resting: longer than between two steps of a wheel that turns. */
const REST_MS = 120;

/** Work that waits while the pages are scrolled. */
export class Rest {
  #timer: ReturnType<typeof setTimeout> | undefined;
  #waiting: (() => void)[] = [];

  /** To be called with every step of scrolling. */
  moved(): void {
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => {
      this.#timer = undefined;
      const waiting = this.#waiting;
      this.#waiting = [];
      for (const go of waiting) go();
    }, REST_MS);
  }

  /** Resolves when nothing moves, at once when nothing does. */
  async reached(): Promise<void> {
    if (this.#timer !== undefined) await new Promise<void>((resolve) => this.#waiting.push(resolve));
  }
}
