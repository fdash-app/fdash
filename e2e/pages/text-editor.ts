import { expect, type Locator, type Page } from "@playwright/test";
import { EditedText } from "./edited-text.ts";
import { ScreenHeader } from "./screen-header.ts";

/** A text file in the built-in editor, as the user edits it (ADR-0061). */
export class TextEditorPage extends EditedText {
  readonly #page: Page;
  readonly #file: string;

  constructor(page: Page, file: string) {
    super(page, file);
    this.#page = page;
    this.#file = file;
  }

  /** The text field has the name of the file. */
  override get area(): Locator {
    return this.screen.root.getByRole("textbox", { name: this.#file, exact: true });
  }

  override get read(): Locator {
    return this.screen.root.getByRole("document", { name: this.#file, exact: true });
  }

  /** What the editor says of the text: whether it is in the file. */
  async expectSaid(state: "Saved" | "Changed"): Promise<void> {
    await expect(this.screen.root.getByRole("status", { name: state, exact: true })).toBeVisible();
  }

  get save(): Locator {
    return new ScreenHeader(this.#page, this.#file).button("Save");
  }

  /** The editor's Save saves without the preview. */
  override async saveNow(): Promise<void> {
    await this.press("Control+S");
  }

  /** The bar at the bottom: the place of the cursor, the encoding and what ends the lines. */
  async expectAbout(text: string): Promise<void> {
    await expect(this.screen.root).toContainText(text);
  }

  get #find(): Locator {
    return this.screen.root.getByRole("searchbox", { name: "Find", exact: true });
  }

  /** What the search found, as it is marked in the text. */
  get mark(): Locator {
    return this.screen.root.getByTestId("text-edit-mark");
  }

  async openFind(): Promise<void> {
    await new ScreenHeader(this.#page, this.#file).button("Find").click();
    await expect(this.#find).toBeFocused();
  }

  async closeFind(): Promise<void> {
    await this.#find.press("Escape");
    await expect(this.#find).toBeHidden();
  }

  /** Looks for a text, or for the next place of it; the focus stays in the field. */
  async find(text?: string): Promise<void> {
    if (text !== undefined) await this.#find.fill(text);
    await this.#find.press("Enter");
    await expect(this.#find).toBeFocused();
  }

  /** The found text is marked, and its start is in the part of the text that is in sight. */
  async expectMarkInSight(text: string): Promise<void> {
    await expect(this.mark).toHaveText(text);
    await expect
      .poll(async () => {
        const [area, mark] = [await this.area.boundingBox(), await this.mark.boundingBox()];
        if (area === null || mark === null) return false;
        const isInRow = mark.x >= area.x && mark.x < area.x + area.width;
        return isInRow && mark.y >= area.y && mark.y < area.y + area.height;
      })
      .toBe(true);
  }

  async scrollBy(pixels: number): Promise<void> {
    await this.area.evaluate((area: { scrollTop: number }, pixels) => {
      area.scrollTop += pixels;
    }, pixels);
  }

  async switchWrap(): Promise<void> {
    await this.press("Alt+Z");
  }

  get #line(): Locator {
    return this.screen.root.getByRole("textbox", { name: "Go to line", exact: true });
  }

  /**
   * Asks for the row "Go to line" until the plugin draws it: keys that come while it starts again are dropped, and fdash
   * waits with that on the page's clock.
   */
  async expectPluginBack(): Promise<void> {
    await expect
      .poll(
        async () => {
          await this.rest();
          if (await this.#line.isVisible()) return true;
          await this.press("Control+G");
          return false;
        },
        { intervals: [500], timeout: 20_000 },
      )
      .toBe(true);
    await this.press("Control+G");
    await expect(this.#line).toBeHidden();
  }

  async goToLine(line: number): Promise<void> {
    await this.press("Control+G");
    const field = this.#line;
    await field.fill(String(line));
    await field.press("Enter");
  }
}
