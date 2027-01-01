import { expect, type Locator, type Page } from "@playwright/test";
import { EditedText } from "./edited-text.ts";
import { ScreenHeader } from "./screen-header.ts";

/** For a finger: a control and the gap around it make the hit area of the tokens for coarse input. */
const CONTROL = 36;
const HIT = 44;

/** Run in the page: the colour of the element's upper border. */
function borderColor(element: unknown): string {
  const view = (element as { readonly ownerDocument: Styled }).ownerDocument.defaultView;
  return view?.getComputedStyle(element).borderTopColor ?? "";
}

interface Styled {
  readonly defaultView: { getComputedStyle(element: unknown): { readonly borderTopColor: string } } | null;
}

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

  /** The other places that it found, as far as they are drawn: in sight and a little beyond. */
  get matches(): Locator {
    return this.screen.root.getByTestId("text-edit-match");
  }

  /** Where the places are that are marked in the part of the text in sight, by rows, from its top left corner. */
  async marksInSight(): Promise<readonly { readonly x: number; readonly y: number }[]> {
    const area = await this.area.boundingBox();
    if (area === null) return [];
    const marks = [...(await this.matches.all()), ...(await this.mark.all())];
    const boxes = await Promise.all(marks.map((mark) => mark.boundingBox()));
    return boxes
      .flatMap((box) => (box === null ? [] : [{ x: box.x - area.x, y: box.y - area.y }]))
      .filter(({ y }) => y >= 0 && y < area.height)
      .sort((one, other) => one.y - other.y || one.x - other.x);
  }

  /** For a text with a place in every row: none is missing between the first and the last one in sight. */
  async expectAllRowsMarked(): Promise<void> {
    const least = await this.area.evaluate((area: { clientHeight: number }) => area.clientHeight / 30);
    await expect
      .poll(async () => {
        const rows = (await this.marksInSight()).map(({ y }) => y);
        const steps = rows.slice(1).map((y, at) => Math.round(y - (rows[at] ?? 0)));
        return rows.length >= least && Math.max(...steps) - Math.min(...steps) <= 1;
      })
      .toBe(true);
  }

  async openFind(): Promise<void> {
    await new ScreenHeader(this.#page, this.#file).button("Find").click();
    await expect(this.#find).toBeFocused();
  }

  /** The field is marked by the colour of its own border, which it loses with the focus. */
  async expectFindFramed(): Promise<void> {
    await expect(this.#find).toBeFocused();
    const framed = await this.#find.evaluate(borderColor);
    await this.#find.blur();
    await expect(this.#find).not.toHaveCSS("border-top-color", framed);
    await this.#find.focus();
  }

  async closeFind(): Promise<void> {
    await this.#find.press("Escape");
    await expect(this.#find).toBeHidden();
  }

  /** Types it letter by letter and leaves Enter to the caller. */
  async typeFind(text: string): Promise<void> {
    await this.#find.pressSequentially(text);
  }

  /** Looks for a text, or for the next place of it; the focus stays in the field. */
  async find(text?: string): Promise<void> {
    if (text !== undefined) await this.#find.fill(text);
    await this.#find.press("Enter");
    await expect(this.#find).toBeFocused();
  }

  /** The small switch of the row "Find" that shows what replaces. */
  get replaceSwitch(): Locator {
    return this.screen.root.getByRole("button", { name: "Show replace", exact: true });
  }

  get replaceWith(): Locator {
    return this.screen.root.getByRole("textbox", { name: "Replace with", exact: true });
  }

  get replace(): Locator {
    return this.screen.root.getByRole("button", { name: "Replace", exact: true });
  }

  get replaceAll(): Locator {
    return this.screen.root.getByRole("button", { name: "Replace all", exact: true });
  }

  /** Opens the search with the field to replace with: by the keys, or with a finger by the switch. */
  async openReplace(by: "keys" | "switch"): Promise<void> {
    if (by === "keys") {
      await this.press("Control+H");
      await expect(this.#find).toBeFocused();
    } else {
      await this.openFind();
      await this.replaceSwitch.click();
    }
    await expect(this.replaceWith).toBeVisible();
  }

  /** What the editor says after "Replace all". */
  async expectReplaced(count: string): Promise<void> {
    await expect(
      this.screen.root.getByRole("status", { name: `Replaced ${count}.`, exact: true }),
    ).toBeVisible();
  }

  /** The fields and buttons of both rows are large enough for a finger and within the screen, and the text has room below them. */
  async expectReplaceFits(): Promise<void> {
    const [screen, area] = [await this.screen.root.boundingBox(), await this.area.boundingBox()];
    const parts = [this.#find, this.replaceSwitch, this.replaceWith, this.replace, this.replaceAll];
    for (const part of parts) {
      const box = await part.boundingBox();
      if (screen === null || area === null || box === null) throw new Error("A part is not shown");
      expect(box.height, part.toString()).toBeGreaterThanOrEqual(CONTROL);
      expect(box.x).toBeGreaterThanOrEqual(screen.x);
      expect(box.x + box.width).toBeLessThanOrEqual(screen.x + screen.width);
      expect(box.y + box.height).toBeLessThanOrEqual(area.y);
    }
    const [first, second] = [await this.#find.boundingBox(), await this.replaceWith.boundingBox()];
    // The switch is in the row of the search, also in the narrowest screen.
    expect((await this.replaceSwitch.boundingBox())?.y).toBe(first?.y);
    expect((second?.y ?? 0) - (first?.y ?? 0)).toBeGreaterThanOrEqual(HIT);
    expect(area?.height).toBeGreaterThan(HIT);
    expect((area?.y ?? 0) + (area?.height ?? 0)).toBeLessThanOrEqual(this.#page.viewportSize()?.height ?? 0);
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

  /** fdash knows that the plugin is gone: a button that needs it rests. */
  async expectPluginAway(): Promise<void> {
    await expect(this.button("Find")).toHaveAttribute("aria-disabled", "true");
  }

  /** The plugin answers again, so what is pressed reaches it. */
  async expectPluginBack(): Promise<void> {
    // It is a new process, which takes as long to start as the machine lets it.
    await expect(this.button("Find")).not.toHaveAttribute("aria-disabled", "true", { timeout: 20_000 });
  }

  async goToLine(line: number): Promise<void> {
    await this.press("Control+G");
    const field = this.#line;
    await field.fill(String(line));
    await field.press("Enter");
  }
}
