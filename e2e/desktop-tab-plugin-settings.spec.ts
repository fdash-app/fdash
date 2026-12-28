import { test } from "./fixtures/test.ts";
import { writeScreensFile, writeViewerFiles } from "./fixtures/work-root.ts";
import { BoardPage } from "./pages/board-page.ts";
import { DescribedScreen } from "./pages/described-screen.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { PluginsPage } from "./pages/plugins-page.ts";

/** "Plugin settings" in the menu of a tab: the page, in the settings, of the plugin that draws the tab. */
const ENTRY = "Plugin settings";
const HELLO = "hello.txt";

async function openTexts(app: FdashApp): Promise<void> {
  writeViewerFiles();
  await app.open();
  await app.left.goTo("/work/texts");
  await app.left.expectFolder("texts");
}

test("the tab of a viewer opens the settings of its plugin, the tab of a folder has no such entry", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const plugins = new PluginsPage(page);
  await openTexts(app);
  await app.left.openTabMenu("texts");
  await app.menus.expectNoItem("Tab texts", ENTRY);
  await app.menus.close("Tab texts");
  await app.left.openWithDoubleClick(HELLO);
  await app.viewers.expectOpen(HELLO, "Text viewer");
  await app.right.openTabMenu(HELLO);
  await app.menus.expectNeighbours(`Tab ${HELLO}`, ["Open with another viewer", ENTRY]);
  await app.menus.choose(`Tab ${HELLO}`, ENTRY);
  await plugins.expectSettingsOf("Text viewer");
});

test("the tab of a plugin's page opens the settings of its plugin, which has none to change", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const board = new BoardPage(page);
  const plugins = new PluginsPage(page);
  await openTexts(app);
  await app.left.click(HELLO, ["Control"]);
  await app.left.list.press("Shift+F10");
  await app.menus.choose("File actions", "Open the board");
  await board.expectOpen();
  await app.right.openTabMenu("Board");
  await app.menus.choose("Tab Board", ENTRY);
  await plugins.expectSettingsOf("E2E board");
});

test("the tab of a described screen opens the settings of its plugin", async ({ page }) => {
  writeScreensFile();
  const app = new FdashApp(page);
  const shelf = new DescribedScreen(page, "Shelf");
  const plugins = new PluginsPage(page);
  await app.open();
  await shelf.openFromList(app);
  await app.right.openTabMenu("Shelf");
  await app.menus.choose("Tab Shelf", ENTRY);
  await plugins.expectSettingsOf("Sample screens");
});
