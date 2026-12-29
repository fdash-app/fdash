import { expect, type Page } from "@playwright/test";

/** In the main window: counts how often it was asked to come forward. */
const COUNT = `(() => {
  window.askedForward = 0;
  window.focus = () => { window.askedForward += 1; };
})()`;

/** What the browser says some seconds after a press. */
const PRESSES_PASSED = `(() => {
  Object.defineProperty(navigator, "userActivation", { value: { isActive: false, hasBeenActive: true } });
})()`;

/** Whether a window with one tab asked for the main window to come to the front. A browser without a screen shows nothing of it. */
export class OwnerInFront {
  readonly #main: Page;

  private constructor(main: Page) {
    this.#main = main;
  }

  static async watch(main: Page): Promise<OwnerInFront> {
    await main.evaluate(COUNT);
    return new OwnerInFront(main);
  }

  /** From now on no press counts any more in `window`. */
  static async pressesPassed(window: Page): Promise<void> {
    await window.evaluate(PRESSES_PASSED);
  }

  async expectAsked(times: number): Promise<void> {
    expect(await this.#main.evaluate("window.askedForward")).toBe(times);
  }
}
