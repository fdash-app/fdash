import { expect, type Locator, type Page } from "@playwright/test";

/** The titles of the details list's columns that are buttons, with the arrow of the sorted one. */
const TITLE = /^(Name|Ext|Size|Modified)( [▲▼])?$/;

/** Runs in the page: keeps every set of titles the left panel ever stood with between two tasks. */
const RECORD = `(() => {
  const seen = new Set();
  window.fdashTitles = seen;
  new MutationObserver(() => {
    const panel = document.querySelector('[aria-label="Left panel"]');
    const titles = [...(panel?.querySelectorAll("button[aria-pressed]") ?? [])]
      .map((button) => button.textContent)
      .filter((text) => ${TITLE}.test(text));
    if (titles.length > 0) seen.add(titles.join(", "));
  }).observe(document, { childList: true, subtree: true, characterData: true });
})()`;

/** The columns of one panel's details list: which of them stand, and whether names are whole. */
export class ListColumns {
  readonly #page: Page;
  readonly #panel: Locator;

  constructor(page: Page, side: "Left" | "Right" = "Left") {
    this.#page = page;
    this.#panel = page.getByRole("region", { name: `${side} panel` });
  }

  /** The titles of the columns shown, such as "Name ▲" and "Size". */
  async expectTitles(...titles: string[]): Promise<void> {
    await expect(this.#panel.getByRole("button", { name: TITLE })).toHaveText(titles);
  }

  /** The name of the row is drawn whole, not cut. */
  async expectWhole(name: string): Promise<void> {
    const row = this.#panel.getByRole("option", { name, exact: true });
    await expect.poll(() => row.evaluate(isWhole, name), { message: `${name} is whole` }).toBe(true);
  }

  /** From the next page load on, every set of titles the left panel stands with is kept. */
  async recordTitles(): Promise<void> {
    await this.#page.addInitScript(RECORD);
  }

  async recordedTitles(): Promise<readonly string[]> {
    return this.#page.evaluate("[...window.fdashTitles]");
  }
}

/** An element as `isWhole` reads it in the page (the e2e code is compiled without the DOM types). */
interface Box {
  readonly textContent: string | null;
  readonly scrollWidth: number;
  readonly clientWidth: number;
  querySelectorAll(selector: string): Iterable<Box>;
}

/** Runs in the page: whether the elements of a row that hold exactly `text` show all of it. */
function isWhole(row: unknown, text: string): boolean {
  const holders = [...(row as Box).querySelectorAll("span")].filter((one) => one.textContent === text);
  // The last is the innermost, which would cut the text.
  const holder = holders.at(-1);
  return holder !== undefined && holder.clientWidth > 0 && holder.scrollWidth <= holder.clientWidth;
}
