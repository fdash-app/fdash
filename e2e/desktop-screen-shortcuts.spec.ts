import { expect, test } from "./fixtures/test.ts";
import { writeScreensFile } from "./fixtures/work-root.ts";
import { AccessibilityScan } from "./pages/accessibility-scan.ts";
import { DescribedScreen } from "./pages/described-screen.ts";
import { FdashApp } from "./pages/fdash-app.ts";

/** Shortcuts that a plugin names in its manifest for a described screen (ADR-0060). */
const SECTION = "Sample screens › Shortcuts";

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
  await expect(screen.field("Wrap")).toBeChecked();
  // Not the search of the browser: it shows the field of the screen and goes into it.
  await screen.pressKeys("Control+f");
  await expect(screen.field("Find")).toBeFocused();
  await screen.pressKeys("n");
  await expect(screen.field("Find")).toHaveValue("n");
  await screen.expectText("Page 2 of 3, wrapped");
  await screen.pressKeys("Alt+z");
  await screen.expectText("Page 2 of 3, not wrapped");
  await new AccessibilityScan(page, info).expectNoViolations("a screen with shortcuts");
  // A disabled button's key does nothing.
  await screen.button("Next").click();
  await expect(screen.button("Next")).toBeDisabled();
  await screen.field("Wrap").focus();
  await screen.pressKeys("n");
  await screen.expectText("Page 3 of 3");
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
