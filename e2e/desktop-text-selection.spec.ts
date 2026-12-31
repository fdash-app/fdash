import type { Page } from "@playwright/test";
import { expect, test } from "./fixtures/test.ts";
import { hugeLine, writeText } from "./fixtures/work-root.ts";
import { BrowserSelection } from "./pages/browser-selection.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { LargeText } from "./pages/large-text.ts";

const LOG = "growing.txt";
const LINES = 20;

async function view(app: FdashApp, page: Page): Promise<LargeText> {
  // Its last line goes on.
  writeText(LOG, Array.from({ length: LINES }, (_, index) => hugeLine(index + 1)).join("\n"));
  await app.open();
  await app.left.goTo("/work/texts");
  await app.left.expectFolder("texts");
  await app.left.cursorTo(LOG);
  await app.left.list.press("F3");
  const text = new LargeText(page, LOG);
  await text.expectFirstLine(1);
  return text;
}

test("a selection made from the bottom up keeps its lower end while the file grows", async ({ page }) => {
  const text = await view(new FdashApp(page), page);
  const selection = new BrowserSelection(page);
  await text.switch("Follow");
  await selection.hold(text.text, 250, 180);
  await expect.poll(() => selection.marked()).toContain("\n");
  const before = await selection.marked();
  writeText(LOG, `\n${hugeLine(LINES + 1)}\n`, "append");
  await expect(async () => {
    await page.clock.runFor(1000);
    await expect(text.text).toContainText(hugeLine(LINES + 1), { timeout: 100 });
  }).toPass();
  await selection.holdOn(text.text, 90);
  await selection.release();
  await expect.poll(async () => (await selection.marked()).length).toBeGreaterThan(before.length);
  const marked = await selection.marked();
  expect(marked.endsWith(before.slice(before.indexOf("\n")))).toBe(true);
  expect(await text.copied()).toBe(marked);
});

test("a text has its selection again when its tab is shown again", async ({ page }) => {
  const app = new FdashApp(page);
  const text = await view(app, page);
  const selection = new BrowserSelection(page);
  await selection.hold(text.text, 90, 180);
  await selection.release();
  await expect.poll(() => selection.marked()).toContain("\n");
  const before = await selection.marked();
  await app.right.tab("Locations").click();
  await expect(text.text).toBeHidden();
  await app.right.tab(LOG).click();
  await expect(text.text).toBeVisible();
  await expect.poll(() => selection.marked()).toBe(before);
  // Also after the browser scrolled and said so.
  await text.switch("Wrap");
  expect(await text.copied()).toBe(before);
});

test("a text that is shown again leaves the caret in the field the user writes in", async ({ page }) => {
  const app = new FdashApp(page);
  const text = await view(app, page);
  const selection = new BrowserSelection(page);
  await selection.hold(text.text, 90, 180);
  await selection.release();
  await expect.poll(() => selection.marked()).toContain("\n");
  await app.right.tab("Locations").click();
  await expect(text.text).toBeHidden();
  await app.left.editPath("/work");
  // Its tab is chosen without a press, which would take the focus.
  await app.right.tab(LOG).dispatchEvent("click");
  await expect(text.text).toBeVisible();
  await expect(app.left.pathField).toBeFocused();
  await page.keyboard.type("/texts");
  await expect(app.left.pathField).toHaveValue("/work/texts");
});
