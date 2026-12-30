import { expect, type Locator, type Page } from "@playwright/test";
import { DescribedScreen } from "./described-screen.ts";
import { ScreenHeader } from "./screen-header.ts";

/** A page's text area as far as it is asked (the e2e code has no DOM types). */
interface Area {
  readonly value: string;
  readonly readOnly: boolean;
  setSelectionRange(from: number, to: number): void;
  dispatchEvent(event: unknown): boolean;
}

interface ClipboardParts {
  readonly DataTransfer: new () => { setData(type: string, text: string): void };
  readonly ClipboardEvent: new (type: string, options: object) => unknown;
}

/** How long the page waits before it gives what was typed to the core. */
const SEND_MS = 1000;

/** The text of a file in the editor of the plugin `sample-editor`, as the user edits it, and what fdash says above it (ADR-0061). */
export class EditedText {
  readonly #page: Page;
  readonly #file: string;
  readonly screen: DescribedScreen;

  constructor(page: Page, file: string) {
    this.#page = page;
    this.#file = file;
    this.screen = new DescribedScreen(page, file);
  }

  get area(): Locator {
    return this.screen.root.getByRole("textbox", { name: "Draft", exact: true });
  }

  /** The text while it is only read. */
  get read(): Locator {
    return this.screen.root.getByRole("document", { name: "Draft", exact: true });
  }

  /** The text is there and can be edited. */
  async expectEditable(text?: string): Promise<void> {
    await expect(this.area).toBeEditable();
    if (text !== undefined) await expect(this.area).toHaveValue(text);
  }

  async expectReadOnly(): Promise<void> {
    await expect(this.area).not.toBeEditable();
  }

  async expectText(text: string): Promise<void> {
    await expect(this.area).toHaveValue(text);
  }

  /** Types at a letter of the text, or where the cursor is. */
  async type(letters: string, at?: number): Promise<void> {
    if (at !== undefined) await this.goTo(at);
    await this.area.pressSequentially(letters);
  }

  /** Puts the cursor before a letter, or selects from there to another one. */
  async goTo(from: number, to = from): Promise<void> {
    await this.area.focus();
    await this.area.evaluate((area: Area, [from, to]) => area.setSelectionRange(from, to), [
      from,
      to,
    ] as const);
  }

  /** Pastes a text, without the clipboard, which belongs to the whole machine. */
  async paste(text: string): Promise<void> {
    await this.area.focus();
    const isLeftToBrowser = await this.area.evaluate((area: Area, text) => {
      const { DataTransfer, ClipboardEvent } = globalThis as unknown as ClipboardParts;
      const clipboardData = new DataTransfer();
      clipboardData.setData("text/plain", text);
      return area.dispatchEvent(
        new ClipboardEvent("paste", { clipboardData, bubbles: true, cancelable: true }),
      );
    }, text);
    // The browser itself pastes only what a user pasted.
    if (isLeftToBrowser) await this.#page.keyboard.insertText(text);
  }

  /** Lets the time pass after which the page gives the core what was typed. */
  async rest(): Promise<void> {
    await this.#page.clock.runFor(SEND_MS);
  }

  async press(key: string): Promise<void> {
    await this.area.press(key);
  }

  /** One of the screen, also in its header. */
  button(name: string): Locator {
    return new ScreenHeader(this.#page, this.#file).button(name);
  }

  /** Where the cursor is, which fdash says itself. */
  async expectPlace(line: string, column: number): Promise<void> {
    await expect(this.screen.root.getByTestId("text-place")).toHaveText(`Line ${line}, column ${column}`);
  }

  /** The line of the cursor. */
  async line(): Promise<number> {
    const place = await this.screen.root.getByTestId("text-place").textContent();
    return Number(/^Line ([\d,]+),/.exec(place ?? "")?.[1]?.replaceAll(",", "") ?? 0);
  }

  /** What the plugin says of it: "editing", "Changed" or "Saving". */
  async expectState(state: "editing" | "Changed" | "elsewhere" | "readOnly" | "tooLarge"): Promise<void> {
    await expect(this.screen.root).toContainText(state);
  }

  /** The lines of fdash above the text, and what the screen itself announces. */
  get #notes(): Locator {
    return this.screen.root.getByRole("status");
  }

  /** What fdash says above the text, with its buttons. */
  async expectNote(text: string | RegExp, ...acts: readonly string[]): Promise<void> {
    await expect(this.#notes).toContainText([text]);
    for (const act of acts) await expect(this.button(act)).toBeVisible();
  }

  async hasNote(text: string): Promise<boolean> {
    return (await this.#notes.allTextContents()).some((note) => note.includes(text));
  }

  /** The one line and its answers are within the width of the screen. */
  async expectNoteFits(...acts: readonly string[]): Promise<void> {
    const screen = await this.screen.root.boundingBox();
    const parts = [this.#notes, ...acts.map((act) => this.button(act))];
    for (const box of await Promise.all(parts.map((part) => part.boundingBox()))) {
      if (screen === null || box === null) throw new Error("The note is not shown");
      expect(box.x).toBeGreaterThanOrEqual(screen.x);
      expect(box.x + box.width).toBeLessThanOrEqual(screen.x + screen.width);
    }
  }

  async expectNoNote(): Promise<void> {
    await expect.poll(async () => (await this.#notes.allTextContents()).join("")).toBe("");
  }

  async answer(act: string): Promise<void> {
    await this.button(act).click();
  }

  /** Saves without the preview, by the keys. */
  async saveNow(): Promise<void> {
    await this.press("Control+Shift+S");
  }

  /** Its tab says that it is not saved, so closing it asks. */
  async closeTab(): Promise<void> {
    const tab = this.#page.getByRole("tab", { name: `${this.#file}, not saved`, exact: true });
    await tab.click({ button: "middle" });
  }

  /** The question about its unsaved changes as its tab closes. */
  async answerClosing(answer: "Save" | "Keep for later" | "Discard"): Promise<void> {
    const dialog = this.#page.getByRole("dialog", { name: "Save the changes?", exact: true });
    await dialog.getByRole("button", { name: answer, exact: true }).click();
    await expect(dialog).toBeHidden();
  }

  /** The letters that an input method shows while the user still chooses among them; `commit` takes them. */
  async compose(...steps: readonly string[]): Promise<void> {
    await this.area.focus();
    const protocol = await this.#page.context().newCDPSession(this.#page);
    for (const text of steps)
      await protocol.send("Input.imeSetComposition", {
        text,
        selectionStart: text.length,
        selectionEnd: text.length,
      });
  }

  async commit(text: string): Promise<void> {
    const protocol = await this.#page.context().newCDPSession(this.#page);
    await protocol.send("Input.insertText", { text });
  }
}
