import type { Page } from "@playwright/test";
import { writeLinesFiles } from "./fixtures/facts-files.ts";
import { expect, test } from "./fixtures/test.ts";
import { DescribedScreen } from "./pages/described-screen.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { LargeText } from "./pages/large-text.ts";

/** A viewer of a plugin that shows a text of fdash steps to the next file: nothing of the file before is shown or told for it. */
const COUNT = 150_000;
/** What the first line of the second file says. */
const SECOND = 500_001;

/** Opens `a.lines`, and has the two files as they are seen in the viewer. */
async function openLines(page: Page) {
  writeLinesFiles(COUNT, SECOND);
  const app = new FdashApp(page);
  await app.open();
  await app.left.goTo("/work/lines");
  await app.left.expectFocused();
  await app.left.cursorTo("a.lines");
  await app.left.list.press("F3");
  const seen = (name: string) => {
    const screen = new DescribedScreen(page, name);
    return { screen, text: new LargeText(page, "Lines", screen.root) };
  };
  return { app, a: seen("a.lines"), b: seen("b.lines") };
}

test("each file has its own place in the text, also when the user steps on while it still scrolls", async ({
  page,
}) => {
  const { app, a, b } = await openLines(page);
  await a.text.expectFirstLine(1);
  // The place is kept once the text stood still for a while, which it does not here: only the step itself says it.
  await app.stopTime();
  await a.text.text.press("PageDown");
  await expect.poll(() => a.text.firstLine()).toBeGreaterThan(1);
  const place = await a.text.restingLine();
  await a.screen.button("Next").click();
  await expect(b.screen.root).toBeVisible();
  await app.runTime();
  await b.text.expectFirstLine(SECOND);

  await b.screen.button("Previous").click();
  await a.text.expectFirstLine(place);
  await a.screen.expectSaved('"texts"');
  await page.reload();
  await a.text.expectFirstLine(place);
});

test("a way to a line and the matches of the file before are nothing of the next one", async ({ page }) => {
  const { a, b } = await openLines(page);
  await a.text.expectFirstLine(1);
  await a.screen.field("Search").fill("Line 000003");
  await a.screen.field("Search").press("Enter");
  await a.screen.expectText("1 of 1");
  const held = await a.text.holdLines();
  await a.screen.button("Line 70000").click();
  await a.screen.button("Next").click();
  await b.text.expectFirstLine(SECOND);
  await b.screen.expectText("Nothing found");
  await held.release();
  // It is no more at work for the file before, and does its work in this one.
  await b.screen.button("Line 70000").click();
  await b.screen.expectText("At line 70000");
  await b.text.expectFirstLine(SECOND + 69_999);
});
