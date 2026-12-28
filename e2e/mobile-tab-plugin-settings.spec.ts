import { expect, test } from "./fixtures/test.ts";
import { writeViewerFiles } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { PluginsPage } from "./pages/plugins-page.ts";

/** "Plugin settings" in the menu of a tab on a phone, where the settings are one column. */
const ENTRY = "Plugin settings";

test("a long-press on the tab of a viewer leads to the settings of its plugin", async ({ page }) => {
  writeViewerFiles();
  const app = new FdashApp(page);
  const plugins = new PluginsPage(page);
  await app.openSingle();
  await app.single.goTo("/work/texts");
  await app.single.longPressTab("texts");
  await app.menus.expectNoItem("Tab texts", ENTRY);
  await app.menus.close("Tab texts");
  await app.single.tapRow("app.log");
  await expect(app.viewers.viewer("app.log")).toBeVisible();
  await app.single.longPressTab("app.log");
  await app.menus.choose("Tab app.log", ENTRY);
  await plugins.expectSettingsOf("E2E logs");
});
