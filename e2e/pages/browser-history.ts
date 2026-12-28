import { expect, type Locator, type Page, type Route } from "@playwright/test";

/**
 * The browser around the app: its address, Back and Forward (the mouse buttons and a phone's
 * system back do the same) and loading an address directly (brief 11.12).
 */
export class BrowserHistory {
  readonly #page: Page;

  constructor(page: Page) {
    this.#page = page;
  }

  /**
   * Loads `address` as a new page (a shared link, a bookmark of the browser) and waits for a list,
   * or for the error a folder that cannot be listed shows instead of it.
   */
  async open(address: string): Promise<void> {
    await this.#page.goto(address);
    await expect(this.#lists.or(this.#page.getByRole("alert"))).not.toHaveCount(0);
  }

  /**
   * Opens `address` on a slow server: `key` is pressed in the page shown before, after the browser asked for the new one.
   * (Nothing can be looked for in a page that waits for another one.)
   */
  async openAndPress(address: string, key: string): Promise<void> {
    await this.#whenAsked(address, async (route) => {
      await this.#page.keyboard.press(key);
      await route.continue();
    });
    await this.open(address);
  }

  /** As {@link openAndPress}, but the server has nothing to show, so the page stays. Without a `key` nothing is pressed. */
  async stayAndPress(address: string, key?: string): Promise<void> {
    await this.#whenAsked(address, async (route) => {
      if (key !== undefined) await this.#page.keyboard.press(key);
      await route.fulfill({ status: 204 });
    });
    await expect(this.#page.goto(address)).rejects.toThrow("net::ERR_ABORTED");
  }

  async #whenAsked(address: string, answer: (route: Route) => Promise<void>): Promise<void> {
    await this.#page.route((url) => `${url.pathname}${url.search}` === address, answer, { times: 1 });
  }

  /** Loads the page again and waits for a list. */
  async reload(): Promise<void> {
    await this.#page.reload();
    await expect(this.#lists).not.toHaveCount(0);
  }

  async back(): Promise<void> {
    await this.#page.goBack({ waitUntil: "commit" });
  }

  async forward(): Promise<void> {
    await this.#page.goForward({ waitUntil: "commit" });
  }

  /** The address bar shows `address`: the page and its query, URL-encoded as the browser shows it. */
  async expectAddress(address: string): Promise<void> {
    await expect(this.#page).toHaveURL((url) => `${url.pathname}${url.search}` === address);
  }

  /** The address has no query parameter `name`. */
  async expectNoParameter(name: string): Promise<void> {
    await expect(this.#page).toHaveURL((url) => !url.searchParams.has(name));
  }

  get #lists(): Locator {
    return this.#page.getByRole("listbox");
  }
}
