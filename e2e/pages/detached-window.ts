import { expect, type Locator, type Page } from "@playwright/test";
import { FdashApp } from "./fdash-app.ts";
import { holdAsWithUnsentText, stayWhenAsked } from "./leaving.ts";
import type { Viewers } from "./viewers.ts";

/** A page in place of the window's own: asks for the tab and closes when it comes. */
const CLOSES_WITH_ITS_TAB = `
  const windowId = decodeURIComponent(location.hash.slice(1));
  const channel = new BroadcastChannel("fdash.windows");
  channel.onmessage = ({ data }) => { if (data.windowId === windowId && data.type === "tab") window.close(); };
  channel.postMessage({ type: "ready", windowId });
`;

/**
 * A viewer or the tab of a plugin in a window of its own (ADR-0038): "Move to a new window" in the tab menu
 * opens it, "Attach back" in its header gives the tab back,
 * and the menu of the tab opens from the start of that header. Of the shell it has the dialogs, the messages and the tab's jobs.
 */
export class DetachedWindow {
  /** The page of the window. */
  readonly page: Page;
  readonly viewers: Viewers;
  /** The parts of the shell that the window has: `plugins`, `jobs`, `messages`. */
  readonly app: FdashApp;

  private constructor(page: Page) {
    this.page = page;
    this.app = new FdashApp(page);
    this.viewers = this.app.viewers;
  }

  /** Moves the shown tab `name` of the right panel, where a viewer of the left one's list opens, to a window. */
  static async open(app: FdashApp, mainPage: Page, name: string, tab = name): Promise<DetachedWindow> {
    const opened = mainPage.waitForEvent("popup");
    await DetachedWindow.ask(app, name, tab);
    return new DetachedWindow(await opened);
  }

  /** Moves the shown tab `name` to a window that takes it and is closed before it shows it, so that the tab stays. */
  static async closedTooEarly(app: FdashApp, mainPage: Page, name: string): Promise<void> {
    const isWindow = (url: URL) => url.pathname === "/window.html";
    const context = mainPage.context();
    await context.route(isWindow, (route) =>
      route.fulfill({ contentType: "text/html", body: `<script>${CLOSES_WITH_ITS_TAB}</script>` }),
    );
    await DetachedWindow.ask(app, name);
    await expect(app.messages.region).toContainText("The new window was closed before it showed the tab");
    await context.unroute(isWindow);
  }

  /** The window's address opened by hand or by the browser's session restore: nobody has a tab for it. */
  static async openWithoutTab(mainPage: Page, id: string): Promise<DetachedWindow> {
    const page = await mainPage.context().newPage();
    await page.goto(`/window.html${id}`);
    return new DetachedWindow(page);
  }

  /** Chooses the command without waiting for a window. `tab`: how the tab is called when it says more than its name. */
  static async ask(app: FdashApp, name: string, tab = name): Promise<void> {
    await app.right.openTabMenu(tab);
    await app.menus.choose(`Tab ${name}`, "Move to a new window");
  }

  /** The button of the window's menu, at the start of its title bar. */
  menuButton(name: string): Locator {
    return this.viewers.viewer(name).getByRole("button", { name: "Menu", exact: true });
  }

  /** The menu of the tab `name`, which a window has too: by its button, by a right click on the title bar, or by the menu key in it. */
  async openMenu(name: string, how: "button" | "right click" | "key" = "button"): Promise<void> {
    if (how === "button") await this.menuButton(name).click();
    else if (how === "key") await this.viewers.pressInHeader(name, "Shift+F10");
    else
      await this.viewers.viewer(name).getByRole("heading", { name, exact: true }).click({ button: "right" });
    await this.app.menus.expectOpen(`Tab ${name}`);
  }

  async chooseInMenu(name: string, item: string): Promise<void> {
    await this.openMenu(name);
    await this.app.menus.choose(`Tab ${name}`, item);
  }

  /** The menu's button is the first thing in the title bar, and the way back the last. */
  async expectMenuFirst(name: string): Promise<void> {
    const boxOf = async (each: Locator) => {
      const box = await each.boundingBox();
      if (box === null) throw new Error("Not shown");
      return box;
    };
    const region = this.viewers.viewer(name);
    const menu = await boxOf(this.menuButton(name));
    const back = await boxOf(region.getByRole("button", { name: "Attach back", exact: true }));
    const frame = await boxOf(region);
    expect(menu.x - frame.x).toBeLessThanOrEqual(16);
    expect(back.x).toBeGreaterThan(menu.x);
    for (const button of await region.getByRole("button").all())
      expect((await boxOf(button)).x).toBeGreaterThanOrEqual(menu.x);
  }

  async attachBack(fileName: string): Promise<void> {
    await this.viewers.viewer(fileName).getByRole("button", { name: "Attach back", exact: true }).click();
  }

  /** The user closes the window, as with the system's button. */
  async close(): Promise<void> {
    await this.page.close({ runBeforeUnload: true });
    await this.expectClosed();
  }

  /**
   * From now on the page asks to stay, as it does while a text is on its way to a plugin. The desktop app's connection cannot be cut from a
   * test, so the page is made to ask; what the window then does is the app's own.
   */
  async holdAsWithUnsentText(): Promise<void> {
    await holdAsWithUnsentText(this.page);
  }

  /** The browser asks once before it closes the window, and the user stays. */
  async staysWhenAsked(closing: () => Promise<void>): Promise<void> {
    await stayWhenAsked(this.page, closing);
    expect(this.page.isClosed()).toBe(false);
  }

  /** Escape closes the window, often before the press is over: Playwright then reports a page that is gone. */
  async closeWithEscape(fileName: string): Promise<void> {
    await this.viewers.pressInHeader(fileName, "Escape").catch((error: unknown) => {
      if (!this.page.isClosed()) throw error;
    });
    await this.expectClosed();
  }

  /** Whether a key pressed in the header is left to the browser. */
  async leavesToBrowser(fileName: string, key: string): Promise<boolean> {
    await this.page.evaluate(
      "addEventListener('keydown', (event) => { globalThis.keyTaken = event.defaultPrevented; })",
    );
    await this.viewers.pressInHeader(fileName, key);
    return (await this.page.evaluate("globalThis.keyTaken")) === false;
  }

  /** The window has no tab and says so. */
  async expectEmpty(): Promise<void> {
    await expect(this.page.getByRole("status")).toContainText("This window has no tab any more");
  }

  async expectMessage(text: string): Promise<void> {
    await expect(this.app.messages.region).toContainText(text);
  }

  async expectClosed(): Promise<void> {
    await expect.poll(() => this.page.isClosed()).toBe(true);
  }
}
