import { expect, test } from "./fixtures/test.ts";
import { writeScreensFile, writeViewerFiles } from "./fixtures/work-root.ts";
import { DescribedScreen } from "./pages/described-screen.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { ScreenHeader } from "./pages/screen-header.ts";

/** The header of a tab on a phone: what the plugin writes, or nothing. */
test("a screen without a header has its room, and its tab still has a name and a menu", async ({ page }) => {
  writeScreensFile();
  const app = new FdashApp(page);
  const bare = new DescribedScreen(page, "Bare");
  const header = new ScreenHeader(page, "Bare");
  await app.openSingle();
  await bare.openOnPhone(app);
  await header.expectNone();
  await app.single.longPressTab("Bare");
  await app.menus.expectOpen("Tab Bare");
});

test("fields of a header are used with a finger", async ({ page }) => {
  writeScreensFile();
  const app = new FdashApp(page);
  const lookup = new DescribedScreen(page, "Lookup");
  const header = new ScreenHeader(page, "Lookup");
  await app.openSingle();
  await lookup.openOnPhone(app);
  await header.expectWithin(header.field("From year"));
  await header.expectOneUnit();
  await header.field("From year").tap();
  await header.field("From year").fill("19x");
  await lookup.expectText("Type a year");
  await header.button("All again").tap();
  await expect(header.field("From year")).toHaveValue("");
  await lookup.expectNoSidewaysScroll();
});

test("another viewer is chosen in the menu of the tab", async ({ page }) => {
  writeViewerFiles();
  const app = new FdashApp(page);
  await app.openSingle();
  await app.single.goTo("/work/texts");
  await app.single.tapRow("app.log");
  await expect(app.viewers.viewer("app.log")).toBeVisible();
  await app.single.longPressTab("app.log");
  await app.menus.choose("Tab app.log", "Open with another viewer");
  await expect(app.viewers.openWith("app.log")).toBeVisible();
});
