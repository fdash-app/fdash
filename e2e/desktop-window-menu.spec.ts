import type { Page } from "@playwright/test";
import { expect, test } from "./fixtures/test.ts";
import { writeScreensFile, writeViewerFiles } from "./fixtures/work-root.ts";
import { BoardPage } from "./pages/board-page.ts";
import { DescribedScreen } from "./pages/described-screen.ts";
import { DetachedWindow } from "./pages/detached-window.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { OwnerInFront } from "./pages/owner-in-front.ts";
import { PluginsPage } from "./pages/plugins-page.ts";
import { SettingsDialog } from "./pages/settings-dialog.ts";

/**
 * The menu of the tab in a window of its own (owner decision 2026-12-28): the same menu with what the window can do, from the
 * start of the title bar.
 */
const LOG = "app.log";
const LOG_VIEWER = "Log viewer";
const TEXT_VIEWER = "Text viewer";
const TITLE = `Tab ${LOG}`;

// The app's window looks at times whether the other one is still there.
test.use({ realClock: true });

async function openTexts(app: FdashApp): Promise<void> {
  writeViewerFiles();
  await app.open();
  await app.left.goTo("/work/texts");
  await app.left.expectFolder("texts");
}

/** `app.log`, which two viewers open, in a window of its own. */
async function logInWindow(app: FdashApp, page: Page): Promise<DetachedWindow> {
  await openTexts(app);
  await app.left.openWithDoubleClick(LOG);
  await app.viewers.expectOpen(LOG, LOG_VIEWER);
  const window = await DetachedWindow.open(app, page, LOG);
  await window.viewers.expectOpen(LOG, LOG_VIEWER);
  return window;
}

test("the menu opens by its button, a right click and the menu key, and lists what the window can do", async ({
  page,
}) => {
  const window = await logInWindow(new FdashApp(page), page);
  await window.expectMenuFirst(LOG);
  for (const how of ["button", "right click", "key"] as const) {
    await window.openMenu(LOG, how);
    await window.app.menus.expectEntries(TITLE, [
      "Close tab",
      "---",
      "Open with another viewer",
      "Plugin settings",
      "Attach back",
    ]);
    await window.app.menus.close(TITLE);
    await window.viewers.expectOpen(LOG, LOG_VIEWER);
  }
});

test("another viewer opens in the same window, and comes back with the tab", async ({ page }) => {
  const app = new FdashApp(page);
  const window = await logInWindow(app, page);
  await window.chooseInMenu(LOG, "Open with another viewer");
  await window.viewers.choose(LOG, TEXT_VIEWER);
  await window.viewers.expectOpen(LOG, TEXT_VIEWER);
  // The window has the new one after it is loaded again, too: its owner knows.
  await window.page.reload();
  await window.viewers.expectOpen(LOG, TEXT_VIEWER);
  await window.chooseInMenu(LOG, "Attach back");
  await window.expectClosed();
  await app.viewers.expectOpen(LOG, TEXT_VIEWER);
});

test("the settings of the plugin open in the main window, also when they are open there", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const plugins = new PluginsPage(page);
  const window = await logInWindow(app, page);
  await app.openSettings();
  await window.chooseInMenu(LOG, "Open with another viewer");
  await window.viewers.choose(LOG, TEXT_VIEWER);
  await window.viewers.expectOpen(LOG, TEXT_VIEWER);
  await window.chooseInMenu(LOG, "Plugin settings");
  await plugins.expectSettingsOf(TEXT_VIEWER);
  await window.expectMessage("The settings of the plugin are open in fdash's main window");
  await window.viewers.expectOpen(LOG, TEXT_VIEWER);
});

test("Close tab closes the window and its tab", async ({ page }) => {
  const app = new FdashApp(page);
  const window = await logInWindow(app, page);
  await window.openMenu(LOG);
  // The window may be gone before the click is over.
  await window.app.menus.choose(TITLE, "Close tab").catch((error: unknown) => {
    if (!window.page.isClosed()) throw error;
  });
  await window.expectClosed();
  await app.tabMoves.expectNames(app.right.tabs, ["Roots"]);
});

test("a described screen is put back to how the plugin made it", async ({ page }) => {
  await page.setViewportSize({ width: 1600, height: 900 });
  writeScreensFile();
  const app = new FdashApp(page);
  await app.open();
  await new DescribedScreen(page, "Shelf").openFromList(app);
  const window = await DetachedWindow.open(app, page, "Shelf");
  const shelf = new DescribedScreen(window.page, "Shelf");
  await shelf.button("Large").click();
  await shelf.expectText("Large covers");
  await window.chooseInMenu("Shelf", "Reset the view");
  await shelf.expectText("Small covers");
});

test("the settings open over a dialog of the main window, which is there again after them", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const window = await logInWindow(app, page);
  await app.left.list.press("F7");
  await app.fileDialog.expectOpen("New folder");
  await app.fileDialog.fillName("New folder", "kept");
  await window.chooseInMenu(LOG, "Plugin settings");
  const settings = new SettingsDialog(page);
  await new PluginsPage(page).expectSettingsOf("E2E logs");
  await settings.expectFocusInside();
  await page.keyboard.press("Escape");
  await expect(settings.dialog).toHaveCount(0);
  await app.fileDialog.expectOpen("New folder");
  await expect(app.fileDialog.nameField("New folder")).toHaveValue("kept");
  await page.keyboard.press("Escape");
  await app.fileDialog.expectClosed("New folder");
});

test("a described screen brings the main window to the front only right after a press", async ({ page }) => {
  writeScreensFile();
  const app = new FdashApp(page);
  await app.open();
  await new DescribedScreen(page, "Covers").openFromList(app);
  const window = await DetachedWindow.open(app, page, "Covers");
  const covers = new DescribedScreen(window.page, "Covers");
  const settings = new SettingsDialog(page);
  const owner = await OwnerInFront.watch(page);
  await covers.button("Settings").click();
  await new PluginsPage(page).expectSettingsOf("Sample screens");
  await owner.expectAsked(1);
  await settings.close();
  await OwnerInFront.pressesPassed(window.page);
  await covers.button("Settings").click();
  await new PluginsPage(page).expectSettingsOf("Sample screens");
  await owner.expectAsked(1);
});

test("a described screen opens the settings of its plugin in the main window", async ({ page }) => {
  writeScreensFile();
  const app = new FdashApp(page);
  await app.open();
  await new DescribedScreen(page, "Covers").openFromList(app);
  const window = await DetachedWindow.open(app, page, "Covers");
  await new DescribedScreen(window.page, "Covers").button("Settings").click();
  await new PluginsPage(page).expectSettingsOf("Sample screens");
  await window.expectMessage("The settings of the plugin are open in fdash's main window");
});

test("the window of a plugin's page has the menu, without what is about a file or a screen", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await openTexts(app);
  await app.left.click("hello.txt");
  await app.left.list.press("Shift+F10");
  await app.menus.choose("File actions", "Open the board");
  await new BoardPage(page).expectOpen();
  const window = await DetachedWindow.open(app, page, "Board");
  await new BoardPage(window.page).expectOpen();
  await window.openMenu("Board", "right click");
  await window.app.menus.expectEntries("Tab Board", ["Close tab", "---", "Plugin settings", "Attach back"]);
  await window.app.menus.choose("Tab Board", "Plugin settings");
  await new PluginsPage(page).expectSettingsOf("E2E board");
  await expect(window.page).toHaveTitle("Board - fdash");
});
