import { expect, test } from "./fixtures/test.ts";
import { writeScreensFile } from "./fixtures/work-root.ts";
import { DescribedScreen } from "./pages/described-screen.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { PluginsPage } from "./pages/plugins-page.ts";

/** What a described screen remembers of how the user likes it: "Shelf" its large covers and the width of its shelves (ADR-0060). */
const SHELVES = "Width of the shelves";

test.use({ viewport: { width: 2400, height: 900 } });

test.beforeEach(() => writeScreensFile());

/** Opens "Shelf", and changes both. Answers the widths before and after. */
async function changeShelf(app: FdashApp, shelf: DescribedScreen) {
  await app.open();
  await shelf.openFromList(app);
  const usual = await shelf.shareAt(SHELVES);
  await shelf.button("Large").click();
  await shelf.expectText("Large covers");
  await shelf.dragSplitter(SHELVES, { dx: 100 });
  const moved = await shelf.shareAt(SHELVES);
  expect(moved).toBeGreaterThan(usual);
  return { usual, moved };
}

test("a screen comes back as the user likes it, even when its tab was closed at once", async ({ page }) => {
  const app = new FdashApp(page);
  const shelf = new DescribedScreen(page, "Shelf");
  const { moved } = await changeShelf(app, shelf);
  // What the last movement left may still wait to be sent.
  await shelf.closeTab();
  await shelf.openFromList(app);
  await shelf.expectText("Large covers");
  await shelf.expectShare(SHELVES, moved);
  await page.reload();
  await shelf.expectText("Large covers");
  await shelf.expectShare(SHELVES, moved);
});

test("a double click puts a border back to where the plugin began, also a remembered one", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const shelf = new DescribedScreen(page, "Shelf");
  const { usual, moved } = await changeShelf(app, shelf);
  await shelf.closeTab();
  await shelf.openFromList(app);
  await shelf.expectShare(SHELVES, moved);
  await shelf.splitter(SHELVES).dblclick();
  await shelf.expectShare(SHELVES, usual);
  await shelf.closeTab();
  await shelf.openFromList(app);
  await shelf.expectShare(SHELVES, usual);
  await shelf.expectText("Large covers");
});

test("the tab's menu puts a screen back to how the plugin made it", async ({ page }) => {
  const app = new FdashApp(page);
  const shelf = new DescribedScreen(page, "Shelf");
  const { usual } = await changeShelf(app, shelf);
  await app.right.openTabMenu("Shelf");
  await app.menus.choose("Tab Shelf", "Reset the view");
  await shelf.expectText("Small covers");
  await shelf.expectShare(SHELVES, usual);
  await page.reload();
  await shelf.expectText("Small covers");
  await app.left.openTabMenu("screens");
  await app.menus.expectNoItem("Tab screens", "Reset the view");
});

test("the plugin's page in the settings resets its screens", async ({ page }) => {
  const app = new FdashApp(page);
  const shelf = new DescribedScreen(page, "Shelf");
  const plugins = new PluginsPage(page);
  await changeShelf(app, shelf);
  await shelf.closeTab();
  await app.openSettings();
  await app.settings.openPlugins();
  await plugins.openSettings("Sample screens");
  await plugins.resetViews("Sample screens");
  await app.settings.close();
  await shelf.openFromList(app);
  await shelf.expectText("Small covers");
});
