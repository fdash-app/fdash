import type { Page } from "@playwright/test";
import { RELEASED_SCREENS } from "./fixtures/released-screens.ts";
import { expect, test } from "./fixtures/test.ts";
import { writeScreensFile } from "./fixtures/work-root.ts";
import { DescribedScreen } from "./pages/described-screen.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { ScreenDialogs } from "./pages/screen-dialogs.ts";

/** The screens of plugins as the SDK of each released version built them: whoever does not build again loses nothing (ADR-0048). */
const TRACKS = "Tracks";
test.use({ viewport: { width: 2400, height: 900 } });

test("some are kept", () => expect(RELEASED_SCREENS).not.toEqual([]));

for (const { version, file } of RELEASED_SCREENS)
  test.describe(`a plugin built for the plugin API ${version}`, () => {
    test.beforeEach(() => writeScreensFile(file));

    const open = async (page: Page, name: string) => {
      const app = new FdashApp(page);
      const screen = new DescribedScreen(page, name);
      await app.open();
      await screen.openFromList(app, file);
      return screen;
    };

    test("stores what is typed and saved", async ({ page }) => {
      const greeting = await open(page, "Greeting");
      await greeting.field("Your name").fill("Ada");
      await greeting.button("Save").click();
      await expect(greeting.button("Save")).toBeEnabled();
      await page.reload();
      await expect(greeting.field("Your name")).toHaveValue("Ada");
    });

    test("comes back at its step after the page was loaded again", async ({ page }) => {
      const importer = await open(page, "Importer");
      await importer.field("Address").fill("somewhere");
      await importer.button("Next").click();
      await importer.expectText("3 albums were found.");
      await importer.expectSaved('"step":"check"');
      await page.reload();
      await importer.expectText("3 albums were found.");
      await importer.button("Back").click();
      await expect(importer.field("Address")).toHaveValue("somewhere");
    });

    test("lets cells be edited, refuses one with its reason, and takes a step back with its keys", async ({
      page,
    }) => {
      const library = await open(page, "Library");
      await library.cell(TRACKS, "Track 0").click();
      await library.press(TRACKS, "F2");
      await library.editor(TRACKS, "Title").fill("First");
      await library.editor(TRACKS, "Title").press("Enter");
      await library.expectText("1 changed, 1 ticked");
      await library.press(TRACKS, "F2");
      await library.editor(TRACKS, "Title").fill("bad");
      await library.editor(TRACKS, "Title").press("Enter");
      await library.expectProblem(TRACKS, "Not this one.");
      await library.press(TRACKS, "Control+z");
      await library.expectText("0 changed");
      await expect(library.cell(TRACKS, "Track 0")).toBeVisible();
    });

    test("searches, chooses and draws the details of a row", async ({ page }) => {
      const library = await open(page, "Library");
      await library.field("Search").pressSequentially("track 9999");
      await library.cell(TRACKS, "Track 9999").click();
      await library.typeInDetails("Track 9999", "Artist", "Somebody");
      await library.expectText("1 changed, 1 ticked");
      await library.chooseRare("Unfold all");
      await expect(library.row(TRACKS, "Track 9999")).toContainText("Somebody");
    });

    test("asks before a button, and Ctrl+Enter presses the main one of its dialog", async ({ page }) => {
      const library = await open(page, "Library");
      const dialogs = new ScreenDialogs(page);
      await dialogs.chooseInRow(library.row(TRACKS, "Track 0"), "Forget the title");
      await dialogs.answer("Forget the title of Track 0?", "Forget the title");
      await library.expectText("1 changed");
      await library.button("Rename the album").click();
      // `autoFocus`, which newer versions of the SDK do not have any more.
      await expect(dialogs.field("Rename the album", "Name")).toBeFocused();
      await page.keyboard.press("Control+Enter");
      await expect(dialogs.dialog("Rename the album")).toBeHidden();
    });
  });
