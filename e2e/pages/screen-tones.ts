import { expect, type Page } from "@playwright/test";
import { DescribedScreen } from "./described-screen.ts";
import { ScreenHeader } from "./screen-header.ts";

/** What the page's own objects answer here; e2e code has no types of the browser. */
interface Box {
  readonly top: number;
  readonly height: number;
}
interface Sign {
  readonly firstElementChild: { getBoundingClientRect(): Box } | null;
  readonly ownerDocument: {
    readonly body: unknown;
    createTreeWalker(
      root: unknown,
      show: number,
    ): { currentNode: unknown; nextNode(): { readonly textContent: string | null } | null };
    createRange(): { selectNodeContents(node: unknown): void; getClientRects(): ArrayLike<Box> };
  };
}
interface Cell {
  readonly textContent: string | null;
  getElementsByTagName(
    name: string,
  ): Iterable<{ readonly scrollWidth: number; readonly clientWidth: number }>;
}
/** `NodeFilter.SHOW_TEXT` */
const TEXTS = 4;

const SIGN = /^(Information|Success|Warning|Error)$/;

/** The signs that say the tone of a part of a described screen, as a screen reader reads them. */
export class ScreenTones {
  readonly #page: Page;
  readonly #name: string;
  readonly #screen: DescribedScreen;

  constructor(page: Page, screen: string) {
    this.#page = page;
    this.#name = screen;
    this.#screen = new DescribedScreen(page, screen);
  }

  /** What is said before the text of a bar with a tone. */
  async expectOfBar(bar: string, tone: string): Promise<void> {
    const signs = this.#screen.root.getByRole("group", { name: bar, exact: true }).getByRole("img");
    await expect(signs).toHaveCount(1);
    await expect(signs).toHaveAccessibleName(tone);
  }

  /** The title in the header, with the sign of its tone. */
  async expectTitle(tone: string, text: string): Promise<void> {
    await expect(this.#page.getByRole("heading", { name: `${tone} ${text}`, exact: true })).toBeVisible();
  }

  /** Every sign is level with the first line of its text: their middles are at most a pixel apart, wherever they stand. */
  async expectLevel(least: number): Promise<void> {
    const signs = new ScreenHeader(this.#page, this.#name).region.getByRole("img", { name: SIGN });
    await expect.poll(() => signs.count()).toBeGreaterThanOrEqual(least);
    const apart = await signs.evaluateAll(
      (all: Sign[], show) =>
        all.map((sign) => {
          const drawn = sign.firstElementChild?.getBoundingClientRect() ?? { top: 0, height: 0 };
          const page = sign.ownerDocument;
          const texts = page.createTreeWalker(page.body, show);
          texts.currentNode = sign;
          const text = texts.nextNode();
          const range = page.createRange();
          if (text !== null) range.selectNodeContents(text);
          const line = range.getClientRects()[0];
          const middle = line === undefined ? Number.NaN : line.top + line.height / 2;
          return { text: text?.textContent, by: Math.abs(drawn.top + drawn.height / 2 - middle) };
        }),
      TEXTS,
    );
    expect(apart.filter(({ by }) => !(by <= 1))).toEqual([]);
  }

  /** The table shows its values whole. */
  async expectNothingCut(table: string): Promise<void> {
    const cells = this.#screen.table(table).getByRole("gridcell");
    await expect
      .poll(() =>
        cells.evaluateAll((all: Cell[]) =>
          all
            .filter((cell) =>
              [...cell.getElementsByTagName("span")].some((one) => one.scrollWidth > one.clientWidth),
            )
            .map((cell) => cell.textContent),
        ),
      )
      .toEqual([]);
  }
}
