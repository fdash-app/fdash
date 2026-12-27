import { expect, type Locator, type Page } from "@playwright/test";

/** The notice in a page that stayed although fdash has restarted, with its Reload button. */
export class RestartNotice {
  readonly #page: Page;
  readonly #reload: Locator;

  constructor(page: Page) {
    this.#page = page;
    this.#reload = page.getByRole("button", { name: "Reload", exact: true });
  }

  /** It shows, and "Restarting…" no longer covers the page. */
  async expectShown(): Promise<void> {
    const notice = this.#page.getByRole("status").filter({ has: this.#reload });
    await expect(notice).toContainText("fdash has restarted.");
    await expect(this.#page.getByRole("alertdialog", { name: "Restarting…" })).toBeHidden();
  }

  /** The user presses Reload; the notice goes with the old page. */
  async reload(): Promise<void> {
    await this.#reload.press("Enter", { noWaitAfter: true });
    await expect(this.#reload).toBeHidden({ timeout: 30_000 });
  }
}
