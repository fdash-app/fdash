import { expect, type Locator, type Page } from "@playwright/test";
import { waitFrames, waitScrollEnd } from "./frames.ts";

/** For `test.use`: lets the browser show its own handles at a selection, and take real fingers from the page (`TextHandles`). */
export const WITH_HANDLES = {
  launchOptions: { args: ["--enable-gpu-benchmarking", "--touch-events=enabled", "--enable-touch-editing"] },
};

type Move =
  | { readonly name: "pointerDown" | "pointerMove"; readonly x: number; readonly y: number }
  | { readonly name: "pause"; readonly duration: number }
  | { readonly name: "pointerUp" };

/** What the browser's own tests give a page (the e2e code has no DOM types). */
interface Fingers {
  readonly chrome: {
    readonly gpuBenchmarking: {
      pointerActionSequence(
        fingers: readonly { readonly source: "touch"; readonly actions: readonly Move[] }[],
        done: () => void,
      ): void;
    };
  };
}

/** Where an element is; it must be there. */
export async function boxOf(element: Locator) {
  const box = await element.boundingBox();
  if (box === null) throw new Error("The element is not to be seen");
  return box;
}

/** The first and the last place of a selection on the screen. */
const ENDS = `(() => {
  const boxes = [...getSelection().getRangeAt(0).getClientRects()].filter(({ width }) => width > 0);
  const [first, last] = [boxes[0], boxes.at(-1)];
  return { first: { x: first.left, y: first.bottom }, last: { x: last.right, y: last.bottom } };
})()`;

/**
 * The handles a phone shows at both ends of a selection. The browser draws them and takes the finger that drags one, so the page hears
 * nothing of it; touches of the DevTools protocol pass them by.
 */
export class TextHandles {
  readonly #page: Page;

  constructor(page: Page) {
    this.#page = page;
  }

  async #finger(actions: readonly Move[]): Promise<void> {
    await this.#page.evaluate(
      (moves) =>
        new Promise<void>((resolve) => {
          const { chrome } = globalThis as unknown as Fingers;
          chrome.gpuBenchmarking.pointerActionSequence([{ source: "touch", actions: moves }], resolve);
        }),
      actions,
    );
  }

  /** Holds a finger on an element, in its middle or so far `below` its top, until the browser selects the word there. It goes by its own clock. */
  async selectWord(element: Locator, below?: number): Promise<void> {
    const box = await boxOf(element);
    const at = { x: box.x + 60, y: box.y + (below ?? box.height / 2) };
    await this.#finger([
      { name: "pointerDown", ...at },
      { name: "pause", duration: 1000 },
      { name: "pointerUp" },
    ]);
    await this.#page.waitForFunction("String(getSelection()).length > 1");
  }

  /** Scrolls the text by a finger, and then on until an end is in the middle of it. */
  async scrollTo(end: "first" | "last", element: Locator): Promise<void> {
    const box = await boxOf(element);
    const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
    const moves = [10, 40, 80].map((by): Move => ({ name: "pointerMove", x, y: y + by }));
    await this.#finger([{ name: "pointerDown", x, y }, ...moves, { name: "pointerUp" }]);
    // The browser scrolls on by itself after the finger, also past the middle.
    await waitScrollEnd(this.#page);
    await expect(async () => {
      const ends = await this.#page.evaluate<Record<"first" | "last", { y: number }>>(ENDS);
      const off = ends[end].y - y;
      await element.evaluate((text: { scrollTop: number }, by) => {
        text.scrollTop += by;
      }, off);
      expect(Math.abs(off)).toBeLessThan(10);
    }).toPass();
    await waitFrames(this.#page, 4);
  }

  /** Taps the text in its middle: on what is selected the browser shows handles that went away. */
  async tap(element: Locator): Promise<void> {
    const { x, y, height } = await boxOf(element);
    await this.#finger([{ name: "pointerDown", x: x + 60, y: y + height / 2 }, { name: "pointerUp" }]);
    await waitFrames(this.#page, 4);
  }

  /** Scrolls the lines sideways by a finger, and then on to so many pixels from their beginning. */
  async scrollAcross(element: Locator, left: number): Promise<void> {
    const box = await boxOf(element);
    const [x, y] = [box.x + box.width / 2, box.y + box.height / 4];
    const moves = [10, 40, 80].map((by): Move => ({ name: "pointerMove", x: x - by, y }));
    // It rests before it goes, so the browser does not scroll on.
    const rest: Move = { name: "pause", duration: 200 };
    await this.#finger([{ name: "pointerDown", x, y }, ...moves, rest, { name: "pointerUp" }]);
    await element.evaluate((text: { scrollLeft: number }, to) => {
      text.scrollLeft = to;
    }, left);
    await waitFrames(this.#page, 4);
  }

  /** Drags the handle of an end by these distances, each from where it was taken. */
  async dragBy(
    end: "first" | "last",
    ways: readonly { readonly x: number; readonly y: number }[],
  ): Promise<void> {
    const ends = await this.#page.evaluate<Record<"first" | "last", { x: number; y: number }>>(ENDS);
    // It hangs below the end.
    const [x, y] = [ends[end].x, ends[end].y + 10];
    await this.#finger([
      { name: "pointerDown", x, y },
      ...ways.flatMap((way): Move[] => [
        { name: "pointerMove", x: x + way.x, y: y + way.y },
        { name: "pause", duration: 30 },
      ]),
      { name: "pointerUp" },
    ]);
  }

  /** Drags the handle of an end through these heights of the window. */
  async drag(end: "first" | "last", heights: readonly number[]): Promise<void> {
    const ends = await this.#page.evaluate<Record<"first" | "last", { y: number }>>(ENDS);
    await this.dragBy(
      end,
      heights.map((height) => ({ x: 5, y: height - ends[end].y - 10 })),
    );
  }
}
