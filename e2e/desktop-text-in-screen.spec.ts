import type { Page } from "@playwright/test";
import { expect, test } from "./fixtures/test.ts";
import { HUGE_LINES, hugeLine, writeForScreen, writeScreensFile } from "./fixtures/work-root.ts";
import { CoreTraffic } from "./pages/core-traffic.ts";
import { DescribedScreen } from "./pages/described-screen.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { LargeText } from "./pages/large-text.ts";

/** A text in a described screen: fdash reads, draws, searches and follows it, the plugin says how and hears how it is (ADR-0060). */
const FILE = "log.screens";
/** What the page sends to the plugin of the screen. */
const TO_PLUGIN = "/plugins/sample-screens/screens/sample-screens.log/messages";

const lines = (from: number, count: number) =>
  Array.from({ length: count }, (_, index) => `${hugeLine(from + index)}\n`).join("");

/** Opens "Log" for a file of `count` lines. */
async function openLog(app: FdashApp, page: Page, count = HUGE_LINES) {
  writeForScreen(FILE, lines(1, count));
  await app.open();
  const log = new DescribedScreen(page, "Log");
  await log.openFromList(app, FILE);
  return { log, text: new LargeText(page, FILE, log.root) };
}

test("a large file is gone through with little of it loaded, and the screen hears where it is", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const { log, text } = await openLog(app, page);
  await text.expectFirstLine(1);
  // The text took the focus.
  await log.pressKeys("End");
  await text.expectLastRow(hugeLine(HUGE_LINES));
  await log.pressKeys("Control+Home");
  await text.expectFirstLine(1);

  await log.field("Line").fill("70000");
  await log.button("Go").click();
  await log.expectText("At line 70000");
  await text.expectFirstLine(70_000);
  await log.field("Line").fill("9999999");
  await log.button("Go").click();
  await log.expectText(`The file has ${HUGE_LINES} lines`);
  await text.expectLastRow(hugeLine(HUGE_LINES));
  expect(await text.loadedCharacters()).toBeLessThan(512 * 1024);
});

test("keys pressed before the text is there are done once it is", async ({ page }) => {
  const app = new FdashApp(page);
  const reading = await new CoreTraffic(page).holdRequests("/fs/content");
  const { log, text } = await openLog(app, page);
  await expect(text.text).toBeFocused();
  await log.pressKeys("End");
  await reading.expectHeld();
  await reading.release();
  await text.expectLastRow(hugeLine(HUGE_LINES));
  await expect(text.text).toBeFocused();
});

test("a search of a large file waits for Enter, counts, and selects the last match as it ends", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const { log, text } = await openLog(app, page);
  await log.button("Find").click();
  await expect(log.field("Text")).toBeFocused();
  await log.field("Text").fill("Line 14999");
  // At once: the search is for what was typed, though both reach the page in one update.
  await log.field("Text").press("Enter");
  await log.expectText("1 of 10");
  await text.expectLineSeen(149_990);
  await log.button("Previous").click();
  await log.expectText("10 of 10");
  await text.expectMarkInView("Line 14999");
  await log.button("Find").click();
  await log.expectText("No search");
  await log.expectText("10 bytes selected");
});

test("a text that is not UTF-8 is read as what it is, or as the user chooses, also after a reload", async ({
  page,
}) => {
  const app = new FdashApp(page);
  // "Příliš žluťoučký kůň" in Windows-1250.
  writeForScreen(FILE, Buffer.from("50f8ed6c699a209e6c759d6f75e86bfd206bf9f20a", "hex"));
  await app.open();
  const log = new DescribedScreen(page, "Log");
  await log.openFromList(app, FILE);
  const text = new LargeText(page, FILE, log.root);
  await expect(text.text).toContainText("Příliš žluťoučký kůň");
  await log.expectText("This file is not valid UTF-8: shown as Windows-1250.");
  await text.expectEncoding("Automatic (Windows-1250)");

  await text.encoding.selectOption("Windows-1252");
  await expect(text.text).toContainText("Pøíliš");
  await log.expectText("bytes in windows-1252");
  await log.expectSaved('"encoding":"windows-1252"');
  await page.reload();
  await expect(text.text).toContainText("Pøíliš");
  await expect(text.encoding).toHaveValue("windows-1252");

  await text.encoding.focus();
  await text.encoding.selectOption("Automatic");
  await expect(text.text).toContainText("Příliš žluťoučký kůň");
  await expect(text.encoding).toBeFocused();
});

test("a text of UTF-8 has no choice of the encoding", async ({ page }) => {
  const app = new FdashApp(page);
  const { text } = await openLog(app, page, 3);
  await text.expectFirstLine(1);
  await expect(text.encoding).toHaveCount(0);
});

test("a small text of the plugin's own is searched as it is typed, and becomes another", async ({ page }) => {
  const app = new FdashApp(page);
  writeScreensFile();
  await app.open();
  const reader = new DescribedScreen(page, "Reader");
  await reader.openFromList(app);
  const text = new LargeText(page, "Notes", reader.root);
  await expect(text.text).toContainText("Call the dentist");
  await reader.button("Find").click();
  const find = text.findField;
  await find.fill("tea");
  await reader.expectText("1 of 2");
  await text.expectMarked({ current: ["tea"], found: ["Tea"] });
  await find.press("Enter");
  await reader.expectText("2 of 2");
  await reader.button("Match case").click();
  await reader.expectText("1 of 1");
  await reader.button("Shorter").click();
  // The match was in view, so the other text is searched by itself.
  await reader.expectText("notFound");
  await expect(text.text).toHaveText("Tea");
});

test("a followed file grows, is replaced, vanishes and comes back", async ({ page }) => {
  const app = new FdashApp(page);
  const { log, text } = await openLog(app, page, 500);
  await text.expectFirstLine(1);
  await app.stopTime();
  const expectLast = (line: number) =>
    expect(async () => {
      await app.passTime(1000);
      expect(await text.lastRow()).toBe(hugeLine(line));
    }).toPass();
  await log.button("Follow").click();
  await expectLast(500);
  writeForScreen(FILE, lines(501, 3), "append");
  await expectLast(503);
  writeForScreen(FILE, lines(1, 100));
  await expectLast(100);

  writeForScreen(FILE, undefined);
  // Between two writes a program may have no file for a moment.
  for (let second = 0; second < 5; second += 1) await app.passTime(1000);
  expect(await text.lastRow()).toBe(hugeLine(100));
  writeForScreen(FILE, lines(1, 200));
  await expectLast(200);
});

test("while the plugin does not answer, the text scrolls, is selected and copied as ever", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const { log, text } = await openLog(app, page);
  await text.expectFirstLine(1);
  await log.button("Find").click();
  await log.field("Text").fill("Line 14999");
  await log.expectText("Search: waiting");
  const held = await new CoreTraffic(page).holdRequests(TO_PLUGIN);
  await log.button("Next").click();
  await text.expectLineSeen(149_990);
  await text.text.focus();
  await log.pressKeys("End");
  await text.expectLastRow(hugeLine(HUGE_LINES));
  await text.expectPlace(/^100 %/);
  await held.expectHeld();
  await log.pressKeys("Control+Home");
  await text.expectFirstLine(1);
  await app.mouse.wheelOver(text.text, 3000);
  await expect.poll(() => text.firstLine()).toBeGreaterThan(50);
  await text.dragBar(0.4);
  await text.drop();
  await expect.poll(() => text.firstLine()).toBeGreaterThan(0.3 * HUGE_LINES);
  await held.release();
});

test("the place in a text stays after the page was loaded again", async ({ page }) => {
  const app = new FdashApp(page);
  const { log, text } = await openLog(app, page);
  await log.field("Line").fill("70000");
  await log.button("Go").click();
  await text.expectFirstLine(70_000);
  await log.expectSaved('"texts"');
  await page.reload();
  await text.expectFirstLine(70_000);
});

test("a file that the plugin closed is not read any more, and what is loaded stays", async ({ page }) => {
  const app = new FdashApp(page);
  const { log, text } = await openLog(app, page);
  await text.expectFirstLine(1);
  await log.button("Close the file").click();
  await log.expectText("Closed");
  await text.text.focus();
  await log.pressKeys("End");
  await log.expectText("The plugin closed the file.");
  await log.pressKeys("Control+Home");
  await text.expectFirstLine(1);
});
