import { expect, type Locator, type Page } from "@playwright/test";
import {
  DUAL_LAYOUT_ABOVE_PX,
  SINGLE_LAYOUT_BELOW_PX,
} from "../../packages/web-core/src/layout/layout-policy.ts";
import { waitFrames } from "./frames.ts";

/** One thing of a line, by its place across. */
interface Part {
  readonly name: string;
  readonly left: number;
  readonly right: number;
}

/** What a line shows at one width of the window. */
interface SeenLine {
  readonly parts: readonly Part[];
  /** The room between the text at the start and the menu; nothing where the menu stands alone. */
  readonly free: number;
  /** The room between the menu and the end of the tab. */
  readonly after: number;
  /** The width of the text. */
  readonly text: number;
}

interface Measured {
  readonly textContent: string | null;
  getAttribute(name: string): string | null;
  getBoundingClientRect(): { readonly left: number; readonly right: number };
}

/** A menu of a described screen that has a name, and the text at the start of its line. */
export class FittedMenu {
  readonly #page: Page;
  readonly #name: string;
  readonly #tab: Locator;
  readonly #text: Locator | undefined;

  constructor(page: Page, tab: string, name: string, title?: string) {
    this.#page = page;
    this.#name = name;
    this.#tab = page.getByRole("region", { name: tab, exact: true });
    this.#text =
      title === undefined ? undefined : this.#tab.getByRole("heading", { name: title, exact: true });
  }

  get #menu(): Locator {
    return this.#tab.getByRole("group", { name: this.#name, exact: true });
  }

  /**
   * It takes the room that its line has and no more, at every width between a phone's and a computer's, on the way down and
   * up: what is hidden would not have fitted, the text at the start keeps some letters, and the end stays at the end.
   */
  async expectRoomUsed(): Promise<void> {
    // Between the two there are two panels or one, by how it was before.
    const widths = Array.from({ length: 41 }, (_, at) => 1300 - at * 25).filter(
      (width) => width < SINGLE_LAYOUT_BELOW_PX || width > DUAL_LAYOUT_ABOVE_PX,
    );
    await expect(this.#menu).toBeVisible();
    const down = await this.#along(widths);
    const up = (await this.#along(widths.toReversed())).toReversed();
    expect(up).toEqual(down);
    const [widest] = down;
    if (widest === undefined) throw new Error("Nothing was seen");
    expect(names(widest), "everything has room in the widest window").not.toContain(this.#name);
    expect(names(down.at(-1) ?? widest), "not in the narrowest one").toContain(this.#name);
    const isAlone = this.#text === undefined;
    for (const [at, seen] of down.entries()) {
      const where = `${this.#name} in a window of ${widths[at]}`;
      const next = widest.parts.find(({ name }) => !names(seen).includes(name));
      if (next !== undefined)
        expect(isAlone ? seen.after : seen.free, where).toBeLessThan(next.right - next.left + MOST_GAP);
      if (isAlone) continue;
      expect(Math.abs(seen.after - widest.after), where).toBeLessThanOrEqual(1);
      expect(seen.free, where).toBeGreaterThanOrEqual(0);
      expect(seen.text, where).toBeGreaterThanOrEqual(LEAST_TITLE);
    }
  }

  async #along(widths: readonly number[]): Promise<SeenLine[]> {
    const { height } = this.#page.viewportSize() ?? { height: 900 };
    const all: SeenLine[] = [];
    for (const width of widths) {
      await this.#page.setViewportSize({ width, height });
      await waitFrames(this.#page, 2);
      all.push(await this.#seen());
    }
    return all;
  }

  async #seen(): Promise<SeenLine> {
    const parts = await this.#menu.getByRole("button").evaluateAll((all: Measured[]) =>
      all.map((one) => {
        const { left, right } = one.getBoundingClientRect();
        return { name: one.getAttribute("aria-label") ?? one.textContent ?? "", left, right };
      }),
    );
    const [tab, text] = await Promise.all([this.#tab.boundingBox(), this.#text?.boundingBox()]);
    const after = Math.round((tab?.x ?? 0) + (tab?.width ?? 0) - (parts.at(-1)?.right ?? 0));
    if (text === undefined || text === null) return { parts, after, free: 0, text: 0 };
    return { parts, after, free: Math.round((parts[0]?.left ?? 0) - text.x - text.width), text: text.width };
  }
}

const names = ({ parts }: SeenLine) => parts.map(({ name }) => name);
/** Two gaps of a line, the wider ones between icons that a finger hits, and what rounding makes of them. */
const MOST_GAP = 48;
/** About twelve letters. */
const LEAST_TITLE = 100;
