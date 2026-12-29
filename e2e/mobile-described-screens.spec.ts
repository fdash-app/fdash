import { expect, test } from "./fixtures/test.ts";
import { writeScreensFile } from "./fixtures/work-root.ts";
import { AccessibilityScan } from "./pages/accessibility-scan.ts";
import { DescribedScreen } from "./pages/described-screen.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { PluginsPage } from "./pages/plugins-page.ts";
import { ScreenTones } from "./pages/screen-tones.ts";
import { SettingsValues } from "./pages/settings-values.ts";

/** The same screens on a phone: the details cover the list, and nothing is wider than the screen. */
test("a tap opens the details over the list, and Back gives the list again", async ({ page }, info) => {
  writeScreensFile();
  const app = new FdashApp(page);
  const library = new DescribedScreen(page, "Library");
  const scan = new AccessibilityScan(page, info);
  await app.openSingle();
  await library.openOnPhone(app);
  await scan.expectNoViolations("the list on a phone");
  await library.tapRow("Tracks", "Track 0");
  await expect(library.details("Track 0")).toBeVisible();
  await library.typeInDetails("Track 0", "Title", "First");
  await expect(library.details("First")).toBeVisible();
  await scan.expectNoViolations("the details on a phone");
  await library.goBackFrom("First");
  await expect(library.details("First")).toBeHidden();
  await library.expectText("1 changed, 0 ticked");
});

test("signs are level with their texts on a phone, and no value is cut beside a column with room", async ({
  page,
}) => {
  writeScreensFile();
  const app = new FdashApp(page);
  const tones = new ScreenTones(page, "Health");
  await app.openSingle();
  await new DescribedScreen(page, "Health").openOnPhone(app);
  await tones.expectLevel(12);
  await tones.expectNothingCut("Disks");
  // So narrow that a text takes two lines.
  await app.resizeTo(200);
  await tones.expectLevel(12);
});

test("a screen on a phone has the phone's settings", async ({ page }) => {
  writeScreensFile();
  const app = new FdashApp(page);
  const plugins = new PluginsPage(page);
  const values = new SettingsValues(app.settings, "tap");
  const covers = new DescribedScreen(page, "Covers");
  await app.openSingle();
  await covers.openOnPhone(app);
  await covers.expectText("The covers are small.");
  await covers.button("Settings").tap();
  await expect(plugins.settingsOf("Sample screens")).toBeVisible();
  await values.showFor("Phone");
  await plugins.chooseSetting("Sample screens", "Size of covers", "Large");
  await app.settings.expectSaved();
  await values.showFor("Everywhere");
  await plugins.expectChoice("Sample screens", "Size of covers", "Small");
  await app.settings.close();
  await covers.expectText("The covers are large.");
});

test("the field over a cell stands alone, without the second line of its row", async ({ page }) => {
  writeScreensFile();
  const app = new FdashApp(page);
  const library = new DescribedScreen(page, "Library");
  await app.openSingle();
  await library.openOnPhone(app);
  await library.tapRow("Tracks", "Track 0");
  await library.goBackFrom("Track 0");
  // Until the plugin answers, the details cover the table, which takes no key.
  await expect(library.details("Track 0")).toBeHidden();
  await expect(library.below("Tracks", "Track 0", "Artist 0")).toBeVisible();
  await library.press("Tracks", "F2");
  await expect(library.editor("Tracks", "Title")).toBeFocused();
  await expect(library.below("Tracks", "Track 0", "Artist 0")).toBeHidden();
  await library.editor("Tracks", "Title").press("Escape");
  await expect(library.below("Tracks", "Track 0", "Artist 0")).toBeVisible();
});

/** The Library with the details of its first track over the list. */
async function openDetails(app: FdashApp, library: DescribedScreen): Promise<void> {
  writeScreensFile();
  await app.openSingle();
  await library.openOnPhone(app);
  await library.tapRow("Tracks", "Track 0");
  await expect(library.details("Track 0")).toBeVisible();
}

test("the phone's Back closes the details as their button does, each time they open, and then leaves the screen", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const library = new DescribedScreen(page, "Library");
  await openDetails(app, library);
  await app.history.back();
  await expect(library.details("Track 0")).toBeHidden();
  await library.tapRow("Tracks", "Track 1 Artist");
  await library.goBackFrom("Track 1");
  await expect(library.details("Track 1")).toBeHidden();
  await library.tapRow("Tracks", "Track 1 Artist");
  await expect(library.details("Track 1")).toBeVisible();
  await app.history.back();
  await expect(library.details("Track 1")).toBeHidden();
  await expect(library.root).toBeVisible();
  await app.history.back();
  await app.single.expectFolder("screens");
});

test("the phone's Back closes a menu or a dialog over the details before the details", async ({ page }) => {
  const app = new FdashApp(page);
  const library = new DescribedScreen(page, "Library");
  await openDetails(app, library);
  await app.header.openMenu();
  await app.history.back();
  await expect(app.header.menu).toBeHidden();
  await expect(library.details("Track 0")).toBeVisible();
  await app.openSettings();
  await expect(app.settings.dialog).toBeVisible();
  await app.history.back();
  await expect(app.settings.dialog).toBeHidden();
  await expect(library.details("Track 0")).toBeVisible();
  await app.history.back();
  await expect(library.details("Track 0")).toBeHidden();
  await expect(library.root).toBeVisible();
});

test("the phone's Back leaves the screen at once after a reload with the details open", async ({ page }) => {
  const app = new FdashApp(page);
  const library = new DescribedScreen(page, "Library");
  await openDetails(app, library);
  await page.reload();
  // The variables of the plugin are kept no longer than its page.
  await expect(library.row("Tracks", "Track 0")).toBeVisible();
  await expect(library.details("Track 0")).toBeHidden();
  await app.history.back();
  await app.single.expectFolder("screens");
});
