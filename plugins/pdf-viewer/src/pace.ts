/** How long work goes on before the page may do something else. */
const WORK_MS = 8;

/** Long work in small steps, between which the page scrolls and answers keys. */
export class Pace {
  #since = performance.now();

  /** To be awaited before each step: lets the page rest when the work went on for long. */
  async step(): Promise<void> {
    if (performance.now() - this.#since < WORK_MS) return;
    await new Promise((resolve) => setTimeout(resolve));
    this.#since = performance.now();
  }
}
