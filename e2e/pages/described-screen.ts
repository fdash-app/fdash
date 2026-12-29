import { expect, type Locator, type Page } from "@playwright/test";
import type { FdashApp } from "./fdash-app.ts";
import { waitFrames } from "./frames.ts";
import { holdKey } from "./held-key.ts";
import { JOB_TIMEOUT } from "./jobs-bar.ts";
import { pointOn } from "./mouse.ts";

type Key = Parameters<Locator["press"]>[0];

interface Measured {
  readonly textContent: string | null;
  getBoundingClientRect(): { readonly right: number; readonly width: number; readonly top: number };
}

/** A described screen of the plugin `tooling/sample-screens` in its tab (ADR-0050). */
export class DescribedScreen {
  readonly #page: Page;
  readonly #name: string;

  constructor(page: Page, name: string) {
    this.#page = page;
    this.#name = name;
  }

  get root(): Locator {
    return this.#page.getByRole("group", { name: this.#name, exact: true });
  }

  /**
   * How wide each column of a table is that has a place of its own, by its title, and what is left between the last one and the end.
   * All of it is read in one moment: a column that goes away between two questions would be waited for in vain.
   */
  async columns(
    table: string,
  ): Promise<{ readonly widths: Readonly<Record<string, number>>; readonly room: number }> {
    const outer = this.table(table);
    const [whole, ...headers] = await outer
      .or(outer.getByRole("columnheader"))
      .evaluateAll((elements: Measured[]) =>
        elements.map((element) => {
          const { right, width } = element.getBoundingClientRect();
          return { title: element.textContent ?? "", right, width };
        }),
      );
    const titled = headers.filter(({ title }) => title !== "");
    return {
      widths: Object.fromEntries(titled.map(({ title, width }) => [title, Math.ceil(width)])),
      room: (whole?.right ?? 0) - Math.max(...headers.map(({ right }) => right)),
    };
  }

  /** Makes the window this wide, and lets the screen draw itself for it. */
  async inWindow(width: number): Promise<void> {
    await this.#page.setViewportSize({ width, height: 900 });
    await waitFrames(this.#page, 2);
  }

  /** Opens it from the menu of the file that `writeScreensFile` made. */
  async openFromList(app: FdashApp, file = "sample.screens"): Promise<void> {
    await app.left.goTo("/work/screens");
    await app.left.click(file);
    await app.left.list.press("Shift+F10");
    await app.menus.choosePluginCommand("File actions", `Open ${this.#name}`);
    await expect(this.root).toBeVisible();
  }

  /**
   * The plugin has described it, with this field in it. A test that routes the live events waits for this before it opens a window: Playwright loses the
   * messages of a routed WebSocket while a popup opens (docs/testing.md "Time and motion").
   */
  async expectDrawn(field: string): Promise<void> {
    await expect(this.field(field)).toBeVisible();
  }

  /** The button can do nothing for the moment, and looks as always. */
  async expectResting(name: string): Promise<void> {
    await expect(this.button(name)).toHaveAttribute("aria-disabled", "true");
    await expect(this.button(name)).toHaveCSS("opacity", "1");
  }

  /** Makes the window so low that the screen ends right below this field. */
  async endBelow(field: Locator): Promise<void> {
    const [screen, box] = await Promise.all([this.root.boundingBox(), field.boundingBox()]);
    const { width, height } = this.#page.viewportSize() ?? { width: 1280, height: 720 };
    if (screen === null || box === null) throw new Error("The field is not drawn");
    const less = screen.y + screen.height - (box.y + box.height + 8);
    await this.#page.setViewportSize({ width, height: Math.floor(height - less) });
    await waitFrames(this.#page, 2);
  }

  /**
   * fdash says that it cannot be reached, or says so no more. The page's clock moves on a second with each look, as the words come after
   * a while and the next attempt to connect waits longer the longer the connection is away (up to 30 s).
   */
  async expectCut(isCut: boolean): Promise<void> {
    const says = async () => {
      await this.#page.clock.runFor(1000);
      return (await this.root.textContent())?.includes("fdash cannot be reached.");
    };
    await expect.poll(says, { intervals: [100], timeout: 15_000 }).toBe(isCut);
  }

  /** The words of fdash stand below the field, which is in sight as a whole. */
  async expectWordsBelow(words: string, field: Locator): Promise<void> {
    const topOfWords = () =>
      this.root
        .getByRole("status")
        .evaluateAll(
          (all: Measured[], text) =>
            all.find((one) => one.textContent?.includes(text) === true)?.getBoundingClientRect().top,
          words,
        );
    const isBelow = async () => {
      // They move there after some seconds.
      await this.#page.clock.runFor(1000);
      const [screen, box, top] = await Promise.all([
        this.root.boundingBox(),
        field.boundingBox(),
        topOfWords(),
      ]);
      if (screen === null || box === null || top === undefined) return "not drawn";
      return box.y >= screen.y && box.y + box.height <= top;
    };
    await expect.poll(isBelow, { timeout: 10_000 }).toBe(true);
  }

  async closeTab(): Promise<void> {
    await this.#page.getByRole("tab", { name: this.#name, exact: true }).click({ button: "middle" });
    await expect(this.root).toBeHidden();
  }

  async openOnPhone(app: FdashApp): Promise<void> {
    await app.single.goTo("/work/screens");
    await app.single.expectFolder("screens");
    await app.single.longPressRow("sample.screens");
    await app.single.action("More actions");
    await app.menus.choosePluginCommand("More actions", `Open ${this.#name}`, "tap");
    await expect(this.root).toBeVisible();
  }

  button(name: string): Locator {
    return this.root.getByRole("button", { name, exact: true });
  }

  field(name: string): Locator {
    return this.root.getByLabel(name, { exact: true });
  }

  table(name: string): Locator {
    return this.root
      .getByRole("treegrid", { name, exact: true })
      .or(this.root.getByRole("grid", { name, exact: true }));
  }

  row(table: string, text: string): Locator {
    return this.table(table).getByRole("row", { name: text });
  }

  /** The rows of a table that have such a text, how many there may be. */
  async expectRows(table: string, text: RegExp, count: number): Promise<void> {
    await expect(this.table(table).getByRole("row", { name: text })).toHaveCount(count);
  }

  cell(table: string, text: string | RegExp): Locator {
    return this.table(table).getByRole("gridcell", { name: text, exact: true });
  }

  /** What a row says on its second line, where a column has no place of its own. */
  below(table: string, row: string, text: string): Locator {
    return this.row(table, row).getByRole("gridcell", { name: text });
  }

  /** The field over the edited cell of a column. */
  editor(table: string, column: string): Locator {
    return this.table(table).getByRole("textbox", { name: column, exact: true });
  }

  async press(table: string, ...keys: readonly Key[]): Promise<void> {
    for (const key of keys) await this.table(table).press(key);
  }

  /** Whether a picture is drawn; the sign for a missing one has the same name. */
  async expectPicture(name: string, drawn: boolean): Promise<void> {
    const width = () =>
      this.root
        .getByRole("img", { name, exact: true })
        .evaluate((element: { readonly naturalWidth?: number }) => element.naturalWidth ?? "a sign");
    await expect.poll(width).toBe(drawn ? 1 : "a sign");
  }

  /** The details of what was chosen, by their title. */
  details(title: string): Locator {
    return this.root.getByRole("region", { name: title, exact: true });
  }

  /** The border between the screen and the details, by its share in percent. */
  get border(): Locator {
    return this.root.getByRole("separator", { name: "Width of the details" });
  }

  async dragBorder(dx: number): Promise<void> {
    const start = await pointOn(this.border);
    await this.#page.mouse.move(start.x, start.y);
    await this.#page.mouse.down();
    await this.#page.mouse.move(start.x + dx, start.y, { steps: 8 });
    await this.#page.mouse.up();
  }

  /** A border in a row or a column that the user may move. */
  splitter(name: string): Locator {
    return this.root.getByRole("separator", { name, exact: true });
  }

  /** Drags a border of a row (`dx`) or a column (`dy`). */
  async dragSplitter(
    name: string,
    { dx = 0, dy = 0 }: { readonly dx?: number; readonly dy?: number },
  ): Promise<void> {
    const start = await pointOn(this.splitter(name));
    await this.#page.mouse.move(start.x, start.y);
    await this.#page.mouse.down();
    await this.#page.mouse.move(start.x + dx, start.y + dy, { steps: 8 });
    await this.#page.mouse.up();
  }

  async shareAt(name: string): Promise<number> {
    return Number(await this.splitter(name).getAttribute("aria-valuenow"));
  }

  async expectShare(name: string, percent: number): Promise<void> {
    await expect(this.splitter(name)).toHaveAttribute("aria-valuenow", String(percent));
  }

  async expectBorder(percent: string): Promise<void> {
    await expect(this.border).toHaveAttribute("aria-valuenow", percent);
  }

  /** Text of the screen that is no name of a control. */
  async expectText(text: string): Promise<void> {
    await expect(this.root).toContainText(text);
  }

  /** Presses the lower edge of the screen, where words stand and no control. */
  async pressFoot(): Promise<void> {
    const box = await this.root.boundingBox();
    if (box === null) throw new Error("The screen is not shown");
    await this.root.click({ position: { x: 20, y: box.height - 12 } });
  }

  /** The screen says so once its plugin runs again: fdash waits up to 5 seconds before it starts one that ended twice within minutes. */
  async expectAgain(text: string): Promise<void> {
    await expect(this.root).toContainText(text, { timeout: JOB_TIMEOUT });
  }

  /** The screen says so of a job once that has ended. */
  async expectOutcome(text: string): Promise<void> {
    await expect(this.root).toContainText(text, { timeout: JOB_TIMEOUT });
  }

  /** Presses keys wherever the focus is. */
  async pressKeys(...keys: readonly Key[]): Promise<void> {
    for (const key of keys) await this.#page.keyboard.press(key);
  }

  /** Holds a key down until something shows. */
  async holdKey(key: Key, until: () => Promise<void>): Promise<void> {
    await holdKey(this.#page, key, until);
  }

  /** The keys that a control says it has. */
  async expectKeys(control: Locator, keys: string): Promise<void> {
    await expect(control).toHaveAttribute("aria-keyshortcuts", keys);
  }

  /** What the screen saves reaches the tab a moment after it shows (`saveState` is gathered). */
  async expectSaved(part: string): Promise<void> {
    const saved = () => this.#page.evaluate<string | null>("localStorage.getItem('fdash.workspace')");
    await expect.poll(saved).toContain(part);
  }

  /** The sign in a cell that says what is wrong. */
  async expectProblem(table: string, reason: string): Promise<void> {
    await expect(this.table(table).getByRole("img", { name: reason })).toBeVisible();
  }

  /** Its plugin is gone, and the tab says so in place of the screen. */
  async expectMissing(): Promise<void> {
    const region = this.#page.getByRole("region", { name: this.#name, exact: true });
    await expect(region).toContainText("This page cannot be shown");
    await expect(this.root).toBeHidden();
  }

  /** The plugin refused what a field holds, and the reason stands at it. */
  async expectRefused(name: string, value: string, reason: string): Promise<void> {
    const field = this.root.getByRole("textbox", { name, exact: true });
    await expect(field).toHaveValue(value);
    await expect(field).toHaveAccessibleDescription(reason);
  }

  async typeInDetails(title: string, field: string, value: string): Promise<void> {
    await this.details(title).getByLabel(field, { exact: true }).fill(value);
  }

  /** Fills fields one after the other as a user does who knows the form: types, and goes on with Tab. */
  async typeWithTab(first: string, texts: readonly string[]): Promise<void> {
    const [begin = "", ...others] = texts;
    await this.typeOver(first, begin);
    for (const text of others) {
      await this.#page.keyboard.press("Tab");
      await this.#page.keyboard.type(text);
    }
  }

  /** Fills fields at once and without keys, as a password manager or the browser does. */
  async fillAtOnce(texts: Readonly<Record<string, string>>): Promise<void> {
    const labels = Object.keys(texts);
    const inputs = await Promise.all(labels.map((label) => this.field(label).elementHandle()));
    await this.#page.evaluate(setTexts, [inputs, Object.values(texts)] as const);
  }

  /** Types over what stands in a field, in whatever record it is. */
  async typeOver(field: string, text: string): Promise<void> {
    await this.field(field).selectText();
    await this.#page.keyboard.type(text);
  }

  /** The browser's undo, with the focus in the field. */
  async undoIn(field: string): Promise<void> {
    await this.field(field).press("ControlOrMeta+z");
  }

  async expectInDetails(title: string, field: string, value: string): Promise<void> {
    await expect(this.details(title).getByLabel(field, { exact: true })).toHaveValue(value);
  }

  /** A tap on the row, as on a phone. */
  async tapRow(table: string, text: string): Promise<void> {
    await this.row(table, text).tap();
  }

  async goBackFrom(title: string): Promise<void> {
    await this.details(title).getByRole("button", { name: "Back", exact: true }).tap();
  }

  /** A button that stands in the menu of the toolbar. */
  async chooseRare(name: string): Promise<void> {
    await this.button("More").click();
    await this.#page.getByRole("menuitem", { name, exact: true }).click();
  }

  /** Those of a bar's buttons and links that it does not show, for {@link expectMenu}: how many fit depends on the fonts of the system. */
  async notInBar(names: readonly string[]): Promise<readonly string[]> {
    const isShown = await Promise.all(
      names.map((name) =>
        this.button(name)
          .or(this.root.getByRole("link", { name, exact: true }))
          .isVisible(),
      ),
    );
    return names.filter((_, at) => isShown[at] !== true);
  }

  /** What the open menu of a bar offers, in its order; `switches` are those that are on or off. */
  async expectMenu(
    names: readonly string[],
    switches: Readonly<Record<string, boolean>> = {},
  ): Promise<void> {
    const items = this.#page.getByRole("menuitem").or(this.#page.getByRole("menuitemcheckbox"));
    await expect(items).toHaveText([...names]);
    for (const [name, checked] of Object.entries(switches))
      await expect(this.#page.getByRole("menuitemcheckbox", { name, exact: true })).toBeChecked({ checked });
  }

  async chooseSwitch(name: string): Promise<void> {
    await this.#page.getByRole("menuitemcheckbox", { name, exact: true }).click();
  }

  /** A panel that opened in the screen, by its name. */
  panel(name: string): Locator {
    return this.root.getByRole("region", { name, exact: true });
  }

  async expectNoSidewaysScroll(): Promise<void> {
    const over = await this.root.evaluate(
      (element: { readonly scrollWidth: number; readonly clientWidth: number }) =>
        element.scrollWidth - element.clientWidth,
    );
    expect(over).toBeLessThanOrEqual(0);
  }
}

/** The part of the page that `setTexts` uses (the e2e code is compiled without the DOM types). */
interface PageEvents {
  Event: new (type: string, options: { bubbles: boolean }) => unknown;
}

interface Input {
  value: string;
  dispatchEvent(event: unknown): void;
}

/** Runs in the page: sets the texts past React, as the browser does, and says so only afterwards. */
function setTexts([inputs, texts]: readonly [readonly unknown[], readonly string[]]): void {
  const { Event } = globalThis as unknown as PageEvents;
  for (const [at, input] of (inputs as Input[]).entries()) {
    Reflect.set(Object.getPrototypeOf(input) as object, "value", texts[at], input);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  }
}
