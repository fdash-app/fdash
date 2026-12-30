import { expect, type Locator, type Page } from "@playwright/test";

/** How high the rows of the left panel's list are, and where the cursor's one stands. */
export class ItemRows {
  readonly #list: Locator;

  constructor(page: Page) {
    this.#list = page.getByRole("region", { name: "Left panel" }).getByRole("listbox");
  }

  /** The row `name` is so many pixels high. */
  async expectHeight(name: string, pixels: number): Promise<void> {
    const row = this.#list.getByRole("option", { name, exact: true });
    await expect.poll(async () => (await row.boundingBox())?.height).toBe(pixels);
  }

  /** The row `name` is in view, whole. */
  async expectInView(name: string): Promise<void> {
    await expect(this.#list.getByRole("option", { name, exact: true })).toBeInViewport({ ratio: 1 });
  }
}
