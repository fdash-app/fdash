import type { Locator, Page } from "@playwright/test";

/** What the browser selects by itself, wherever that is. */
export class BrowserSelection {
  readonly #page: Page;

  constructor(page: Page) {
    this.#page = page;
  }

  /** A command of the browser's own menu. It gives no key, which the DevTools protocol has to name and the page would hear. */
  async #choose(command: "selectAll" | "paste"): Promise<void> {
    await this.#page.evaluate(
      "addEventListener('keydown', (event) => event.stopImmediatePropagation(), { capture: true, once: true })",
    );
    const session = await this.#page.context().newCDPSession(this.#page);
    await session.send("Input.dispatchKeyEvent", { type: "rawKeyDown", commands: [command] });
    await session.detach();
  }

  /** "Select all", without the key Ctrl+A, which the app would hear. */
  selectAll(): Promise<void> {
    return this.#choose("selectAll");
  }

  /** "Paste", which a phone offers where one can write. */
  paste(): Promise<void> {
    return this.#choose("paste");
  }

  /** What is marked: nothing that cannot be selected. */
  marked(): Promise<string> {
    return this.#page.evaluate("String(getSelection())");
  }

  /** Presses the mouse at so many pixels below the top of an element and selects up to the next heights; it stays pressed. */
  async hold(element: Locator, from: number, ...heights: readonly number[]): Promise<void> {
    await element.hover({ position: { x: 100, y: from } });
    await this.#page.mouse.down();
    await this.holdOn(element, ...heights);
  }

  /** Goes on with the mouse that is pressed. */
  async holdOn(element: Locator, ...heights: readonly number[]): Promise<void> {
    const box = await element.boundingBox();
    if (box === null) throw new Error("There is nothing to select in");
    for (const height of heights) await this.#page.mouse.move(box.x + 100, box.y + height, { steps: 5 });
  }

  async release(): Promise<void> {
    await this.#page.mouse.up();
  }

  /** Selects from the middle of an element to a point, both in parts of its size; the point may lie outside. */
  async drag(element: Locator, to: { readonly x: number; readonly y: number }): Promise<void> {
    const box = await element.boundingBox();
    if (box === null) throw new Error("There is nothing to select in");
    const start = [box.x + 30, box.y + box.height / 2] as const;
    // A press on what is selected would drag it.
    await this.#page.mouse.click(...start);
    await this.#page.waitForFunction("String(getSelection()) === ''");
    await this.#page.mouse.move(...start);
    await this.#page.mouse.down();
    await this.#page.mouse.move(box.x + to.x * box.width, box.y + to.y * box.height, { steps: 5 });
    await this.#page.mouse.up();
  }
}
