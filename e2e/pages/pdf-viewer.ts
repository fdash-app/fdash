import { expect, type FrameLocator, type Locator, type Page } from "@playwright/test";
import { type Marks, type PanelRow, panelRow, seenMarks } from "./viewer-find.ts";
import { Viewers } from "./viewers.ts";

const TITLE = "PDF viewer";

/**
 * The built-in PDF viewer's page (M5, M1-17) inside a viewer opened on `fileName`: each page a
 * group named "Page N" (busy until drawn) of its picture and its text, the Page and Zoom statuses and its buttons.
 */
export class PdfViewerPage {
  readonly #page: Page;
  readonly #frame: FrameLocator;
  readonly #fileName: string;

  constructor(page: Page, fileName: string) {
    this.#page = page;
    this.#fileName = fileName;
    this.#frame = new Viewers(page).page(fileName, TITLE);
  }

  pdfPage(number: number): Locator {
    return this.#frame.getByRole("group", { name: `Page ${String(number)}`, exact: true });
  }

  /** The pages whose text is there, by their numbers, and how often it is. */
  async texts(marker: string): Promise<readonly string[]> {
    const pages = await this.#frame.getByRole("group", { name: /^Page \d+$/ }).allTextContents();
    return pages.flatMap((text, index) => {
      const times = text.split(marker).length - 1;
      return times === 0 ? [] : [`${String(index + 1)}: ${String(times)}`];
    });
  }

  /** Keys pressed before the browser draws the page again. */
  async pressAtOnce(...keys: readonly string[]): Promise<void> {
    await this.#frame.getByRole("main").evaluate((element, pressed) => {
      const { defaultView: view } = (element as unknown as { ownerDocument: { defaultView: View } })
        .ownerDocument;
      interface View {
        KeyboardEvent: new (type: string, init: { key: string }) => object;
        dispatchEvent(event: object): void;
      }
      for (const key of pressed) view.dispatchEvent(new view.KeyboardEvent("keydown", { key }));
    }, keys);
  }

  /** Presses "Next" of "Find" again as soon as the match before is said, when the text of its page is not there yet. */
  async hurryOn(times: number): Promise<void> {
    const next = await this.find.button("Next").elementHandle();
    await this.find.outcome.evaluate(
      async (element, { button, count }) => {
        interface View {
          MutationObserver: new (
            seen: () => void,
          ) => {
            observe(target: unknown, what: { childList: boolean }): void;
            disconnect(): void;
          };
        }
        const { defaultView: view } = (element as unknown as { ownerDocument: { defaultView: View } })
          .ownerDocument;
        for (let time = 0; time < count; time += 1) {
          await new Promise<void>((resolve) => {
            const said = new view.MutationObserver(() => {
              said.disconnect();
              resolve();
            });
            said.observe(element, { childList: true });
            (button as unknown as { click(): void }).click();
          });
        }
      },
      { button: next, count: times },
    );
  }

  /** What is drawn of page `number`, under its text. */
  picture(number: number): Locator {
    return this.pdfPage(number).getByTestId("pdf-page-picture");
  }

  /** Page `number` is drawn: its canvas is shown, no longer busy, and has pixels. */
  async expectDrawn(number: number): Promise<void> {
    const page = this.pdfPage(number);
    await expect(page).toBeVisible();
    await expect(page).toHaveAttribute("aria-busy", "false");
    expect(
      await this.picture(number).evaluate((element: { width: number; height: number }) => element.width),
    ).toBeGreaterThan(0);
  }

  /** Whether page `number` has dark pixels (its text) beside the white paper. */
  async hasInk(number: number): Promise<boolean> {
    return this.picture(number).evaluate((element) => {
      const canvas = element as unknown as {
        width: number;
        height: number;
        getContext(kind: "2d"): {
          getImageData(x: number, y: number, w: number, h: number): { data: Uint8ClampedArray };
        };
      };
      const { data } = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height);
      for (let index = 0; index < data.length; index += 4) {
        if ((data[index] ?? 255) < 100 && (data[index + 3] ?? 0) > 0) return true;
      }
      return false;
    });
  }

  get position(): Locator {
    return this.#frame.getByRole("status", { name: "Page" });
  }

  get zoom(): Locator {
    return this.#frame.getByRole("status", { name: "Zoom" });
  }

  /** Why the document is not shown (a read failed, a password), when it is not. */
  get note(): Locator {
    return this.#frame.getByRole("note");
  }

  /** The row "Find" under the header, its field and what is said about the search. */
  get find(): PanelRow {
    return panelRow(this.#frame, "Find");
  }

  /** The matches marked in the view, once they are these. */
  async expectMarked(marks: Marks): Promise<void> {
    await expect.poll(() => seenMarks(this.#frame.getByRole("main"))).toEqual(marks);
  }

  button(
    name: "Find" | "Previous page" | "Next page" | "Zoom in" | "Zoom out" | "Fit to width" | "Retry",
  ): Locator {
    return this.#frame.getByRole("button", { name, exact: true });
  }

  /** The keys that a button tells screen readers; the first one also stands in its tooltip. */
  async expectKeys(name: "Next page" | "Zoom in" | "Find", keys: string): Promise<void> {
    await expect(this.button(name)).toHaveAttribute("aria-keyshortcuts", keys);
  }

  /** Puts the focus on the pages. */
  async focus(): Promise<void> {
    await this.#frame.getByRole("main").focus();
  }

  /** A key pressed in the page (its pages have the focus from the start). */
  async press(key: string): Promise<void> {
    await expect(new Viewers(this.#page).frameElement(this.#fileName, TITLE)).toBeFocused();
    await this.#page.keyboard.press(key);
  }
}
