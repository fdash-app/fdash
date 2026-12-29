import { existsSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "./fixtures/test.ts";
import { WORK_ROOT, writeScreensFile } from "./fixtures/work-root.ts";
import { AccessibilityScan } from "./pages/accessibility-scan.ts";
import { DescribedScreen } from "./pages/described-screen.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { ScreenHeader } from "./pages/screen-header.ts";

/** Shortcuts that a plugin names in its manifest for a described screen (ADR-0060). */
const SECTION = "Sample screens › Shortcuts";
const MESSAGES = "/plugins/sample-screens/screens/sample-screens.shortcuts/messages";

test.beforeEach(() => writeScreensFile());

test("keys do what their elements do, or what the screen does itself, and a field keeps its letters", async ({
  page,
}, info) => {
  const app = new FdashApp(page);
  const screen = new DescribedScreen(page, "Shortcuts");
  await app.open();
  await screen.openFromList(app);
  await screen.expectText("Page 1 of 3, not wrapped");
  await screen.expectKeys(screen.button("Next"), "N");
  await screen.pressKeys("n");
  await screen.expectText("Page 2 of 3");
  await screen.pressKeys("Alt+z");
  await screen.expectText("Page 2 of 3, wrapped");
  await expect(screen.button("Wrap")).toHaveAttribute("aria-pressed", "true");
  // Not the search of the browser: it shows the field of the screen and goes into it.
  await screen.pressKeys("Control+f");
  await expect(screen.field("Find")).toBeFocused();
  await screen.pressKeys("n");
  await expect(screen.field("Find")).toHaveValue("n");
  await screen.expectText("Page 2 of 3, wrapped");
  // A select gets the focus by its keys, and leaves the letters that are shortcuts to the screen.
  const order = new ScreenHeader(page, "Shortcuts").select("Order");
  await screen.expectKeys(order, "O");
  await screen.button("Next").focus();
  await screen.pressKeys("o");
  await expect(order).toBeFocused();
  await screen.pressKeys("Alt+z");
  await screen.expectText("Page 2 of 3, not wrapped");
  await new AccessibilityScan(page, info).expectNoViolations("a screen with shortcuts");
  // A disabled button's key does nothing.
  await screen.button("Next").click();
  await expect(screen.button("Next")).toBeDisabled();
  await screen.pressKeys("n");
  await screen.expectText("Page 3 of 3");
});

test("a shortcut pressed before the screen is drawn is done once it is", async ({ page }) => {
  const app = new FdashApp(page);
  const screen = new DescribedScreen(page, "Shortcuts");
  await app.open();
  const opening = await app.traffic.holdRequests("/plugins/sample-screens/screens/sample-screens.shortcuts");
  await screen.openFromList(app);
  await opening.expectHeld();
  await screen.pressKeys("Control+f");
  await opening.release();
  await expect(screen.field("Find")).toBeFocused();
  await screen.pressKeys("o");
  await expect(screen.field("Find")).toHaveValue("o");
});

test("the keys of a field put the focus into it while the plugin hears nothing, so the next letter is the field's", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const screen = new DescribedScreen(page, "Shortcuts");
  await app.open();
  await screen.openFromList(app);
  // The field is not there yet, so the plugin shows it.
  await screen.pressKeys("Control+f");
  await expect(screen.field("Find")).toBeFocused();
  await screen.expectKeys(screen.field("Find"), "Control+F");
  await screen.pressKeys("o");
  await screen.expectText("Page 1 of 3, not wrapped");
  const held = await app.traffic.holdRequests(MESSAGES);
  await screen.button("Next").focus();
  await screen.pressKeys("Alt+z");
  await held.expectHeld();
  await screen.pressKeys("Control+f", "n");
  await expect(screen.field("Find")).toBeFocused();
  // Its text was selected, and "n" is the key of Next elsewhere.
  await expect(screen.field("Find")).toHaveValue("n");
  await held.release();
  await screen.expectText("Page 1 of 3, wrapped");
  await expect(screen.field("Find")).toHaveValue("n");
});

test("Enter in a field goes on and Shift+Enter of a shortcut back, also while they are held", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const screen = new DescribedScreen(page, "Shortcuts");
  await app.open();
  await screen.openFromList(app);
  await screen.expectText("Page 1 of 3");
  await screen.pressKeys("Control+f");
  await expect(screen.field("Find")).toBeFocused();
  await screen.pressKeys("Enter");
  await screen.expectText("Page 2 of 3");
  await screen.pressKeys("Shift+Enter");
  await screen.expectText("Page 1 of 3");
  await screen.holdKey("Enter", () => screen.expectText("Page 3 of 3"));
  await screen.holdKey("Shift+Enter", () => screen.expectText("Page 1 of 3"));
  await expect(screen.field("Find")).toBeFocused();
});

test("the keys stay the screen's when what has the focus is disabled", async ({ page }) => {
  const app = new FdashApp(page);
  const screen = new DescribedScreen(page, "Shortcuts");
  await app.open();
  // A job that Ctrl+Z of fdash would undo.
  await app.right.goTo("/work/dst");
  await app.right.expectFolder("dst");
  await app.left.goTo("/work/src");
  await app.left.expectFolder("src");
  await app.left.click("a.txt");
  await app.press("F6");
  await app.fileDialog.confirm("Move");
  await app.fileDialog.expectClosed("Move");
  await expect.poll(() => existsSync(join(WORK_ROOT, "dst/a.txt"))).toBe(true);

  await screen.openFromList(app);
  await screen.button("Next").focus();
  await screen.pressKeys("n");
  await screen.expectText("Page 2 of 3");
  await screen.pressKeys("n");
  await screen.expectText("Page 3 of 3");
  await expect(screen.button("Next")).toBeDisabled();
  await screen.pressKeys("Alt+z");
  await screen.expectText("Page 3 of 3, wrapped");
  await screen.button("Back").focus();
  await screen.pressKeys("Control+z");
  await screen.expectText("Page 2 of 3");
  await screen.pressKeys("Control+z");
  await screen.expectText("Page 1 of 3");
  await expect(screen.button("Back")).toBeDisabled();
  // With a dialog of fdash in front the next key would do nothing.
  await screen.pressKeys("Control+z", "n");
  await screen.expectText("Page 2 of 3");
});

test("the settings have the shortcuts of a screen, and a key set there works at once", async ({
  page,
}, info) => {
  const app = new FdashApp(page);
  const screen = new DescribedScreen(page, "Shortcuts");
  await app.open();
  await app.openSettings();
  await app.settings.openShortcuts();
  const { shortcuts } = app;
  await expect(shortcuts.group(SECTION)).toBeVisible();
  await shortcuts.expectChords("Next", ["N"]);
  await shortcuts.record("Next", "Enter");
  await expect(shortcuts.message("Next")).toContainText("fdash keeps Enter");
  await shortcuts.record("Next", "Alt+z");
  await expect(shortcuts.message("Next")).toContainText("Alt+Z is also used by Wrap long lines.");
  await shortcuts.answerConflict("Next", "Replace");
  await shortcuts.removeChord("Next", "N");
  await shortcuts.expectChords("Next", ["Alt+Z"]);
  await shortcuts.expectChords("Wrap long lines", []);
  await shortcuts.record("Forget everything", "F8");
  await shortcuts.save();
  await expect(shortcuts.row("Forget everything")).toContainText("In this screen F8 does not run Delete");
  await new AccessibilityScan(page, info).expectNoViolations("the shortcuts of a plugin");
  await app.settings.close();

  await screen.openFromList(app);
  await screen.expectText("Page 1 of 3, not wrapped");
  await screen.pressKeys("n", "Alt+z");
  await screen.expectText("Page 2 of 3, not wrapped");
  await screen.expectKeys(screen.button("Forget"), "F8");
  await page.reload();
  await screen.expectText("Page 1 of 3");
  await screen.expectKeys(screen.button("Next"), "Alt+Z");
});
