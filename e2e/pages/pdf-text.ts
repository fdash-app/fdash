import { expect, type Locator, type Page } from "@playwright/test";
import type { PdfViewerPage } from "./pdf-viewer.ts";

interface Box {
  readonly left: number;
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
}

/** The DOM as far as the text of a page is looked at (the e2e code has no DOM types). */
interface TextNode {
  readonly data: string;
}
interface TextRange {
  setStart(node: TextNode, offset: number): void;
  setEnd(node: TextNode, offset: number): void;
  getBoundingClientRect(): Box;
}
interface PageElement {
  readonly ownerDocument: {
    createTreeWalker(root: unknown, what: number): { nextNode(): TextNode | null };
    createRange(): TextRange;
    getSelection(): { toString(): string } | null;
  };
}
interface Canvas {
  readonly width: number;
  readonly height: number;
  getBoundingClientRect(): Box;
  getContext(kind: "2d"): {
    getImageData(x: number, y: number, w: number, h: number): { readonly data: Uint8ClampedArray };
  };
}

/** How far the letters of a word may begin from where its text does, as a part of its height: letters have a blank beside them. */
const NEAR = 0.15;

/** The text over the pages of the PDF viewer: where words lie, what is selected and what is copied. */
export class PdfText {
  readonly #page: Page;
  readonly #viewer: PdfViewerPage;

  constructor(page: Page, viewer: PdfViewerPage) {
    this.#page = page;
    this.#viewer = viewer;
  }

  /** Where a word lies in the page's own frame. */
  async #boxOf(page: Locator, word: string): Promise<Box> {
    return page.evaluate((element: PageElement, sought) => {
      const { ownerDocument: view } = element;
      const texts = view.createTreeWalker(element, 4);
      for (let node = texts.nextNode(); node !== null; node = texts.nextNode()) {
        const at = node.data.indexOf(sought);
        if (at === -1) continue;
        const range = view.createRange();
        range.setStart(node, at);
        range.setEnd(node, at + sought.length);
        const { left, top, right, bottom } = range.getBoundingClientRect();
        return { left, top, right, bottom };
      }
      throw new Error(`No text "${sought}"`);
    }, word);
  }

  /** The letters of a word drawn on the page lie where its text does. It has to stand alone in its line. */
  async expectOverItsPicture(number: number, word: string): Promise<void> {
    await expect(async () => {
      await this.#viewer.expectDrawn(number);
      const text = await this.#boxOf(this.#viewer.pdfPage(number), word);
      const ink = await this.#viewer.picture(number).evaluate((element, box) => {
        const canvas = element as unknown as Canvas;
        const shown = canvas.getBoundingClientRect();
        const scale = canvas.width / (shown.right - shown.left);
        const [x, y] = [
          Math.max(0, Math.round((box.left - shown.left - 10) * scale)),
          Math.max(0, Math.round((box.top - shown.top - 4) * scale)),
        ];
        const width = Math.round((box.right - box.left + 20) * scale);
        const height = Math.round((box.bottom - box.top + 8) * scale);
        const { data } = canvas.getContext("2d").getImageData(x, y, width, height);
        const found = { left: width, top: height, right: 0, bottom: 0 };
        for (let at = 0; at < width * height; at += 1) {
          if ((data[at * 4] ?? 255) > 140) continue;
          const [column, row] = [at % width, Math.floor(at / width)];
          found.left = Math.min(found.left, column);
          found.right = Math.max(found.right, column + 1);
          found.top = Math.min(found.top, row);
          found.bottom = Math.max(found.bottom, row + 1);
        }
        return {
          left: shown.left + (x + found.left) / scale,
          right: shown.left + (x + found.right) / scale,
          top: shown.top + (y + found.top) / scale,
          bottom: shown.top + (y + found.bottom) / scale,
        };
      }, text);
      const near = Math.max(1.5, NEAR * (text.bottom - text.top));
      expect(Math.abs(ink.left - text.left)).toBeLessThanOrEqual(near);
      expect(Math.abs(ink.right - text.right)).toBeLessThanOrEqual(near);
      expect(ink.top).toBeGreaterThanOrEqual(text.top - 1);
      expect(ink.bottom).toBeLessThanOrEqual(text.bottom + 1);
      expect(ink.bottom - ink.top).toBeGreaterThan((text.bottom - text.top) / 3);
    }).toPass({ timeout: 10_000 });
  }

  /** How far down the screen a word begins. */
  async topOf(number: number, word: string): Promise<number> {
    const left = await this.edgeOf(number, word, "left");
    const { top, bottom } = await this.#boxOf(this.#viewer.pdfPage(number), word);
    return left.y - (bottom - top) / 2;
  }

  /** The point at the left edge of a word on the screen, or at its right one. */
  async edgeOf(number: number, word: string, edge: "left" | "right") {
    const page = this.#viewer.pdfPage(number);
    const box = await this.#boxOf(page, word);
    const [seen, own] = [
      await page.boundingBox(),
      await page.evaluate((element: { getBoundingClientRect(): Box }) => {
        const { left, top } = element.getBoundingClientRect();
        return { left, top };
      }),
    ];
    if (seen === null) throw new Error("The page is not shown");
    return {
      x: seen.x - own.left + box[edge] + (edge === "left" ? 1 : -1),
      y: seen.y - own.top + (box.top + box.bottom) / 2,
    };
  }

  /** Drags the mouse from one point to another in small steps; what is selected after each. */
  async drag(from: { x: number; y: number }, to: { x: number; y: number }): Promise<readonly string[]> {
    const { mouse } = this.#page;
    await mouse.move(from.x, from.y);
    await mouse.down();
    const seen: string[] = [];
    const steps = Math.ceil(Math.hypot(to.x - from.x, to.y - from.y) / 4);
    for (let step = 1; step <= steps; step += 1) {
      const part = step / steps;
      await mouse.move(from.x + (to.x - from.x) * part, from.y + (to.y - from.y) * part);
      seen.push(await this.selected());
    }
    await mouse.up();
    return seen;
  }

  /** Clicks the paper of a page near its corner, where it has no text. */
  async clickPaper(number: number): Promise<void> {
    const paper = this.#viewer.pdfPage(number);
    await paper.click({ position: { x: 5, y: 5 } });
  }

  async selected(): Promise<string> {
    return this.#viewer
      .pdfPage(1)
      .evaluate((element: PageElement) => element.ownerDocument.getSelection()?.toString() ?? "");
  }

  /** What Ctrl+C puts into the clipboard, by the kinds it has. */
  async copied(): Promise<Readonly<Record<string, string>>> {
    const page = this.#viewer.pdfPage(1);
    const event = await page.evaluateHandle((element) => {
      const view = (element as unknown as { ownerDocument: object }).ownerDocument as {
        addEventListener(type: "copy", listener: (event: CopyEvent) => void): void;
      };
      interface CopyEvent {
        readonly clipboardData: { readonly types: readonly string[]; getData(type: string): string } | null;
      }
      const copied: Record<string, string> = {};
      view.addEventListener("copy", ({ clipboardData }) => {
        for (const type of clipboardData?.types ?? []) copied[type] = clipboardData?.getData(type) ?? "";
      });
      return copied;
    });
    await this.#page.keyboard.press("Control+c");
    await expect.poll(async () => Object.keys(await event.jsonValue()).length).toBeGreaterThan(0);
    return event.jsonValue();
  }
}
