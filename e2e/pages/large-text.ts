import { expect, type FrameLocator, type Locator, type Page } from "@playwright/test";
import { waitFrames } from "./frames.ts";
import { CommandMenus } from "./menus.ts";
import { Touch } from "./touch.ts";
import { type Marks, type PanelRow, panelRow, seenMarks } from "./viewer-find.ts";
import { Viewers } from "./viewers.ts";

interface Box {
  readonly left: number;
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
}

/** An element as far as the text at a point of it is asked for (the e2e code has no DOM types). */
interface Scroller {
  getBoundingClientRect(): Box;
  readonly clientHeight: number;
  readonly ownerDocument: {
    elementFromPoint(x: number, y: number): { readonly textContent: string | null } | null;
  };
}

/** The text viewer on a file it does not load whole: what is seen of it, and the bar that stands for all of it. */
export class LargeText {
  readonly #page: Page;
  readonly #fileName: string;
  readonly #screen: Locator | undefined;

  /** `screen`: the described screen it stands in, instead of the text viewer. */
  constructor(page: Page, fileName: string, screen?: Locator) {
    this.#page = page;
    this.#fileName = fileName;
    this.#screen = screen;
  }

  get #frame(): FrameLocator {
    return new Viewers(this.#page).page(this.#fileName, "Text viewer");
  }

  get text(): Locator {
    if (this.#screen === undefined) return new Viewers(this.#page).shownText;
    return this.#screen.getByRole("document", { name: this.#fileName, exact: true });
  }

  /** Of a described screen: the field "Find", beside a button of that name. */
  get findField(): Locator {
    return (this.#screen ?? this.#frame).getByRole("textbox", { name: "Find", exact: true });
  }

  /** Of a described screen: where the user is, which fdash says itself. */
  async expectPlace(place: RegExp): Promise<void> {
    await expect((this.#screen ?? this.#frame).getByTestId("text-place")).toHaveText(place);
  }

  get bar(): Locator {
    return (this.#screen ?? this.#frame).getByRole("scrollbar", { name: "Place in the file", exact: true });
  }

  /** The bar for the width of the lines, there only without word wrap. */
  get lowerBar(): Locator {
    return this.#frame.getByRole("scrollbar", { name: "Place in the lines", exact: true });
  }

  /** What stands in the place of a text that takes long to come, while no row is open. */
  get loading(): Locator {
    return this.#frame.getByRole("status");
  }

  /** The choice of the encoding that fdash has above a text whose encoding may be another one, where the plugin has none itself. */
  get encoding(): Locator {
    return (this.#screen ?? this.#frame).getByRole("combobox", { name: "Encoding", exact: true });
  }

  async expectEncoding(name: string): Promise<void> {
    await expect(this.encoding.getByRole("option", { name, exact: true, selected: true })).toBeAttached();
  }

  /** A button of the viewer's header. */
  button(name: string): Locator {
    return new Viewers(this.#page).viewer(this.#fileName).getByRole("button", { name, exact: true });
  }

  /** Opens the menu behind the dots of the header. */
  async #openMore(): Promise<Locator> {
    await this.button("More").click();
    return new CommandMenus(this.#page).named("More");
  }

  /** Switches Wrap, Follow or Numbers behind the dots of the header. */
  async switch(name: string): Promise<void> {
    const menu = await this.#openMore();
    await menu.getByRole("menuitemcheckbox", { name, exact: true }).click();
    await expect(menu).toBeHidden();
  }

  async expectSwitched(name: string, isOn: boolean): Promise<void> {
    const menu = await this.#openMore();
    await expect(menu.getByRole("menuitemcheckbox", { name, exact: true })).toBeChecked({ checked: isOn });
    await this.#page.keyboard.press("Escape");
    await expect(menu).toBeHidden();
    // It was only looked at: whoever reads is in the text.
    await this.text.focus();
  }

  /** The encodings behind the dots of the header. */
  async openEncodings(): Promise<Locator> {
    const menu = await this.#openMore();
    await menu.getByRole("menuitem", { name: "Encoding", exact: true }).click();
    return this.#page.getByRole("menuitemradio");
  }

  async chooseEncoding(name: string): Promise<void> {
    await this.openEncodings();
    await this.pickEncoding(name);
  }

  /** Of the encodings that are open. */
  async pickEncoding(name: string): Promise<void> {
    const choice = this.#page.getByRole("menuitemradio", { name, exact: true });
    await choice.click();
    await expect(choice).toBeHidden();
  }

  /** The number of the line at the top, as the line under the text says it, is the one the line says of itself. */
  async expectNumbered(): Promise<void> {
    await expect(async () => {
      const line = (await this.firstLine()).toLocaleString("en-US");
      const place = this.#frame.getByTestId("text-place");
      await expect(place).toHaveText(new RegExp(`Line ${line}$`), { timeout: 500 });
    }).toPass({ timeout: 10_000 });
  }

  /**
   * The numbers beside the lines, which stand nowhere but in the picture: they are the same as when the browser lays out all the blocks
   * together, where nothing keeps them from counting on.
   */
  async expectNumbersDrawn(): Promise<void> {
    const drawn = await this.text.screenshot();
    const layOut = (how: string) =>
      this.text.evaluate(
        (
          element: { querySelectorAll(of: string): Iterable<{ style: { contentVisibility: string } }> },
          visibility,
        ) => {
          for (const block of element.querySelectorAll("pre > div"))
            block.style.contentVisibility = visibility;
        },
        how,
      );
    await layOut("visible");
    const together = await this.text.screenshot();
    await layOut("");
    expect(drawn.equals(together), "the numbers are drawn as they are counted").toBe(true);
  }

  /** The row under the header with this name ("Go to line"), its field and what came of it. */
  panel(name: string): PanelRow {
    const { row, field, outcome, button } = panelRow(this.#frame, name);
    return {
      row,
      field: field.or(row.getByRole("searchbox")),
      outcome,
      button: (label) => button(label === "Close" ? `Close “${name}”` : label),
    };
  }

  /** What is wrong with the field of a row under the header, which is said at once. */
  problemIn(name: string): Locator {
    return this.panel(name).row.getByRole("alert");
  }

  /** What is typed into the field is large enough that a phone does not zoom the page into it. */
  async expectNotZoomedInto(field: Locator): Promise<void> {
    const size = await field.evaluate(
      (element: { ownerDocument: { defaultView: { getComputedStyle(of: object): { fontSize: string } } } }) =>
        element.ownerDocument.defaultView.getComputedStyle(element).fontSize,
    );
    expect(Number.parseFloat(size)).toBeGreaterThanOrEqual(16);
  }

  /** What is selected, said under the text. */
  get selected(): Locator {
    return this.#frame.getByRole("status", { name: "Selection", exact: true });
  }

  /** The line with this number is somewhere in the view. */
  async expectLineSeen(line: number): Promise<void> {
    await expect(async () => {
      const [first, last] = [await this.firstLine(), Number(/^Line (\d+) /.exec(await this.lastRow())?.[1])];
      expect(first).toBeLessThanOrEqual(line);
      expect(last).toBeGreaterThanOrEqual(line);
    }).toPass({ timeout: 10_000 });
  }

  async expectMarked(marks: Marks): Promise<void> {
    await expect.poll(() => seenMarks(this.text)).toEqual(marks);
  }

  /** At least so many other matches are marked in the view. */
  async expectManyMarked(text: string, least: number): Promise<void> {
    const count = async () => (await seenMarks(this.text)).found.filter((mark) => mark === text).length;
    await expect.poll(count).toBeGreaterThanOrEqual(least);
  }

  /** The match the reader is at can be seen. */
  async expectMarkInView(text: string): Promise<void> {
    await expect.poll(async () => (await seenMarks(this.text)).current).toEqual([text]);
  }

  /** Lets fdash's searches of the text wait until they are released. */
  holdSearches(): Promise<{ readonly release: () => Promise<void> }> {
    return this.#hold(/\/fs\/matches\?/);
  }

  /** The same for the counting of lines. */
  holdLines(): Promise<{ readonly release: () => Promise<void> }> {
    return this.#hold(/\/fs\/lines\?/);
  }

  async #hold(url: RegExp): Promise<{ readonly release: () => Promise<void> }> {
    let release: () => void = () => undefined;
    const released = new Promise<void>((resolve) => (release = resolve));
    await this.#page.route(url, async (route) => {
      await released;
      // The page may have given up on it.
      await route.fallback().catch(() => undefined);
    });
    return {
      release: async () => {
        release();
        await this.#page.unroute(url);
      },
    };
  }

  /** The text of the row \`down\` pixels under the top of the view. */
  async #rowAt(down: number): Promise<string> {
    return this.text.evaluate((element: Scroller, y) => {
      const { left, top } = element.getBoundingClientRect();
      const row = element.ownerDocument.elementFromPoint(
        left + 80,
        top + (y < 0 ? element.clientHeight + y : y),
      );
      return (row?.textContent ?? "").split("\n")[0] ?? "";
    }, down);
  }

  /** The number the line at the top says of itself. */
  async firstLine(): Promise<number> {
    return Number(/^Line (\d+) /.exec(await this.#rowAt(2))?.[1] ?? 0);
  }

  /** The line at the top once the browser has ended its scrolling, which takes some frames and no time of the page's clock. */
  async restingLine(): Promise<number> {
    const top = () => this.text.evaluate((element: { readonly scrollTop: number }) => element.scrollTop);
    await expect(async () => {
      const before = await top();
      await waitFrames(this.#page, 4);
      expect(await top()).toBe(before);
    }).toPass({ timeout: 10_000 });
    return this.firstLine();
  }

  /** How many letters the row at the top has, those out of view too. */
  async expectFirstRowLength(letters: number): Promise<void> {
    await expect.poll(async () => (await this.#rowAt(12)).length).toBe(letters);
  }

  async expectFirstLine(line: number): Promise<void> {
    await expect.poll(() => this.firstLine()).toBe(line);
  }

  /** The line at the top is one of these. */
  async expectFirstLineIn(from: number, to: number): Promise<void> {
    await expect.poll(() => this.firstLine()).toBeGreaterThanOrEqual(from);
    expect(await this.firstLine()).toBeLessThanOrEqual(to);
  }

  /** The text of the row at the bottom of the view. */
  lastRow(): Promise<string> {
    return this.#rowAt(-14);
  }

  /** The line at the bottom of the view starts with this. */
  async expectLastRow(text: string): Promise<void> {
    await expect.poll(() => this.lastRow()).toBe(text);
  }

  /** Drags the thumb from where it is by a part of the bar's length. */
  async dragBar(part: number, options: { readonly steps?: number } = {}): Promise<void> {
    const box = await this.bar.boundingBox();
    if (box === null) throw new Error("The bar is not shown");
    const position = Number(await this.bar.getAttribute("aria-valuenow")) / 100;
    const [x, y] = [box.x + box.width / 2, box.y + 16 + position * (box.height - 32)];
    await this.#page.mouse.move(x, y);
    await this.#page.mouse.down();
    await this.#page.mouse.move(x, y + part * box.height, { steps: options.steps ?? 1 });
  }

  /** Drags the thumb from the top by a part of the bar's length, with a finger that comes down beside it. */
  async dragBarByFinger(part: number): Promise<void> {
    const box = await this.bar.boundingBox();
    if (box === null) throw new Error("The bar is not shown");
    const from = { x: box.x - 20, y: box.y + 16 };
    await new Touch(this.#page).swipe(from, { x: from.x, y: from.y + part * box.height });
  }

  async drop(): Promise<void> {
    await this.#page.mouse.up();
  }

  /** Presses the bar near its lower end. */
  async pressUnderThumb(): Promise<void> {
    const box = await this.bar.boundingBox();
    if (box === null) throw new Error("The bar is not shown");
    await this.#page.mouse.click(box.x + box.width / 2, box.y + box.height - 4);
  }

  /** Presses the lower bar near its right end. */
  async pressLowerBarEnd(): Promise<void> {
    const box = await this.lowerBar.boundingBox();
    if (box === null) throw new Error("The lower bar is not shown");
    await this.#page.mouse.click(box.x + box.width - 4, box.y + box.height / 2);
  }

  /** The bar tells a position of the file, in percent. */
  async expectPosition(from: number, to = from): Promise<void> {
    const percent = async () => Number(await this.bar.getAttribute("aria-valuenow"));
    await expect.poll(percent).toBeGreaterThanOrEqual(from);
    expect(await percent()).toBeLessThanOrEqual(to);
  }

  /** The ranges of files that are read from now on. */
  recordRanges(): readonly { readonly from: number; readonly to: number }[] {
    const ranges: { from: number; to: number }[] = [];
    this.#page.on("request", (request) => {
      const range = /^bytes=(\d+)-(\d+)$/.exec(request.headers().range ?? "");
      if (range !== null) ranges.push({ from: Number(range[1]), to: Number(range[2]) });
    });
    return ranges;
  }

  /** How many characters of the file the page holds in its text. */
  async loadedCharacters(): Promise<number> {
    return this.text.evaluate(
      (element: { textContent: string | null }) => (element.textContent ?? "").length,
    );
  }

  /** Copies what is selected and answers it as an editor would paste it. */
  async copied(): Promise<string> {
    return this.text.evaluate((element: { ownerDocument: object }) => {
      const view = element.ownerDocument as {
        execCommand(name: string): boolean;
        addEventListener(
          type: "copy",
          listener: (event: CopyEvent) => void,
          options: { once: boolean },
        ): void;
      };
      interface CopyEvent {
        readonly clipboardData: { getData(type: string): string } | null;
      }
      let text = "";
      view.addEventListener("copy", (event) => (text = event.clipboardData?.getData("text/plain") ?? ""), {
        once: true,
      });
      view.execCommand("copy");
      return text;
    });
  }
}
