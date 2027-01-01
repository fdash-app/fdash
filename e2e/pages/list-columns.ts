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

/** The part of the DOM these functions read (the e2e code has no DOM types). */
interface Element_ {
  readonly children: ArrayLike<Element_>;
  readonly firstElementChild: Element_;
  readonly textContent: string | null;
  readonly ownerDocument: {
    createRange(): { selectNodeContents(node: Element_): void; getBoundingClientRect(): Edges };
  };
  getBoundingClientRect(): Edges;
}

interface Edges {
  readonly left: number;
  readonly right: number;
}

/** Where what each cell of a row shows begins and ends: the Name's icon, the others' text. */
function cellEdges(row: unknown): Edges[] {
  const { children, ownerDocument } = row as Element_;
  return Array.from(children, (cell, at) => {
    const range = ownerDocument.createRange();
    range.selectNodeContents(at === 0 ? cell.firstElementChild : cell);
    const box = at === 0 ? cell.firstElementChild.getBoundingClientRect() : range.getBoundingClientRect();
    return { left: box.left, right: box.right };
  });
}

/** What each cell of a row shows. */
function cellTexts(row: unknown): string[] {
  return Array.from((row as Element_).children, (cell) => cell.textContent ?? "");
}

/** Where a title's own text begins and ends; its sort arrow is after it, before it in a right aligned column. */
function titleEdges(button: unknown): Edges {
  const { firstElementChild, ownerDocument } = button as Element_;
  const range = ownerDocument.createRange();
  range.selectNodeContents(firstElementChild.firstElementChild);
  const box = range.getBoundingClientRect();
  return { left: box.left, right: box.right };
}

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

  /**
   * How far each title's text stands from its column's cells in the row `name`, in pixels: from their left, the
   * right aligned Size from their right. The Name's title stands over the row's icon, where its column begins.
   */
  async titleOffsets(name: string): Promise<Record<string, number>> {
    const row = this.#panel.getByRole("option", { name, exact: true });
    const cells = await row.evaluate(cellEdges);
    const offsets: Record<string, number> = {};
    for (const [at, title] of (await this.#panel.getByRole("button", { name: TITLE }).all()).entries()) {
      const text = (await title.textContent())?.split(" ")[0] ?? "";
      const edges = await title.evaluate(titleEdges);
      const right = text === "Size";
      offsets[text] = Math.abs(
        right ? edges.right - (cells[at]?.right ?? 0) : edges.left - (cells[at]?.left ?? 0),
      );
    }
    return offsets;
  }

  /** What the first cells of the row named `name` show, from the Name on. */
  async expectCells(name: string, ...texts: string[]): Promise<void> {
    const row = this.#panel.getByRole("option", { name, exact: true });
    await expect.poll(async () => (await row.evaluate(cellTexts)).slice(0, texts.length)).toEqual(texts);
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
