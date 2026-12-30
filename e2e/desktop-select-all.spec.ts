import type { Page } from "@playwright/test";
import { expect, test } from "./fixtures/test.ts";
import { hugeLine, writeForScreen, writeScreensFile, writeText } from "./fixtures/work-root.ts";
import { BrowserSelection } from "./pages/browser-selection.ts";
import { DescribedScreen } from "./pages/described-screen.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { waitFrames } from "./pages/frames.ts";
import { LargeText } from "./pages/large-text.ts";

/** "Select all" in the menu of the browser, which no key tells the app of. */
const linesOf = (word: string, count: number) =>
  Array.from({ length: count }, (_, index) => `${word} ${String(index + 1)}`);

async function view(app: FdashApp, page: Page, file: string): Promise<LargeText> {
  await app.left.click(file);
  await app.left.list.press("F3");
  await app.viewers.expectOpen(file, "Text viewer");
  const text = new LargeText(page, file);
  // The viewer is there before its text is read: until then there is nothing to select.
  await expect(text.text).not.toBeEmpty();
  return text;
}

async function openTexts(page: Page): Promise<FdashApp> {
  const app = new FdashApp(page);
  await app.open();
  await app.left.goTo("/work/texts");
  await app.left.expectFolder("texts");
  return app;
}

test("it selects all of a large file, and marks nothing but its lines", async ({ page }) => {
  const lines = Array.from({ length: 60_000 }, (_, index) => `${hugeLine(index + 1)}\n`).join("");
  writeText("log.txt", lines);
  const app = await openTexts(page);
  const text = await view(app, page, "log.txt");
  const selection = new BrowserSelection(page);
  await text.text.click();
  await selection.selectAll();
  await expect.poll(() => text.copied()).toBe(lines);
  const marked = (await selection.marked()).trimEnd();
  expect(marked.startsWith(hugeLine(1))).toBe(true);
  expect(lines.startsWith(marked)).toBe(true);

  // What can be selected around it again is not marked now.
  await text.switch("Numbers");
  await text.expectSwitched("Numbers", true);
  expect((await selection.marked()).trimEnd()).toBe(marked);
  expect(await text.copied()).toBe(lines);
});

for (const [ending, last] of [
  ["a line break", "\n"],
  ["a letter", ""],
] as const)
  test(`it can be given again, also after Ctrl+A and in another place, in a file that ends with ${ending}`, async ({
    page,
  }) => {
    const all = Array.from({ length: 60_000 }, (_, index) => hugeLine(index + 1)).join("\n") + last;
    writeText("again.txt", all);
    const app = await openTexts(page);
    const text = await view(app, page, "again.txt");
    const selection = new BrowserSelection(page);
    await text.text.press("Control+a");
    const selectAndCopy = async () => {
      await selection.selectAll();
      await waitFrames(page, 4);
      expect(await text.copied()).toBe(all);
    };
    await selectAndCopy();
    await text.text.press("End");
    await text.expectLastRow(hugeLine(60_000));
    expect(await text.copied()).toBe(all);
    await selectAndCopy();
    await text.text.press("Home");
    await text.expectFirstLine(1);
    expect(await text.copied()).toBe(all);
    await selectAndCopy();
  });

test("a key that takes less after it was given twice takes less", async ({ page }) => {
  const all = linesOf("line", 50).join("\n");
  writeText("less.txt", all);
  const app = await openTexts(page);
  const text = await view(app, page, "less.txt");
  const selection = new BrowserSelection(page);
  await text.text.click();
  for (const _ of [1, 2]) {
    await selection.selectAll();
    await waitFrames(page, 4);
  }
  expect(await text.copied()).toBe(all);
  await selection.selectAll();
  await text.text.press("Shift+ArrowLeft");
  await expect.poll(() => text.copied()).toBe(all.slice(0, -1));
});

test("a text whose selection went to another one has none any more", async ({ page }) => {
  writeText("two.txt", "two\n".repeat(300));
  writeForScreen("log.screens", "one\n".repeat(300));
  const app = await openTexts(page);
  const log = new DescribedScreen(page, "Log");
  await log.openFromList(app, "log.screens");
  await app.left.goTo("/work/texts");
  await view(app, page, "two.txt");
  await app.right.openTabMenu("two.txt");
  await app.menus.chooseIn("Tab two.txt", "Move tab", "To other panel");
  const one = new LargeText(page, "log.screens", log.root);
  const selection = new BrowserSelection(page);
  await one.text.click();
  await selection.selectAll();
  await log.expectText("1200 bytes selected");
  // Not by a press, which would take the selection away before.
  await new LargeText(page, "two.txt", app.viewers.viewer("two.txt")).text.focus();
  await selection.selectAll();
  await expect(log.root).not.toContainText("bytes selected");
});

test("of two texts it selects the one that was pressed last", async ({ page }) => {
  const [one, two] = [linesOf("one", 300), linesOf("two", 300)];
  writeText("one.txt", one.join("\n"));
  writeText("two.txt", two.join("\n"));
  const app = await openTexts(page);
  await view(app, page, "one.txt");
  await view(app, page, "two.txt");
  await app.right.openTabMenu("two.txt");
  await app.menus.chooseIn("Tab two.txt", "Move tab", "To other panel");
  const selection = new BrowserSelection(page);
  for (const [file, lines] of [
    ["one.txt", one],
    ["two.txt", two],
  ] as const) {
    const text = new LargeText(page, file, app.viewers.viewer(file));
    await text.text.click();
    await selection.selectAll();
    await expect.poll(async () => (await selection.marked()).trim()).toBe(lines.join("\n"));
    expect(await text.copied()).toBe(lines.join("\n"));
  }
});

test("a selection dragged out of the text stays in it", async ({ page }) => {
  const lines = linesOf("line", 300);
  writeText("drag.txt", lines.join("\n"));
  const app = await openTexts(page);
  const text = await view(app, page, "drag.txt");
  const selection = new BrowserSelection(page);
  for (const [x, y] of [
    [0.5, 1.03],
    [0.5, -0.03],
    [-0.5, 0.5],
  ] as const) {
    await selection.drag(text.text, { x, y });
    const marked = (await selection.marked()).trim();
    expect(marked.length).toBeGreaterThan(20);
    expect(lines.join("\n")).toContain(marked);
  }
});

test("in the screen of a plugin it marks only words of the screen", async ({ page }) => {
  writeScreensFile();
  const app = new FdashApp(page);
  const library = new DescribedScreen(page, "Library");
  await app.open();
  await library.openFromList(app);
  await library.expectText("0 changed, 0 ticked");
  await library.pressFoot();
  const selection = new BrowserSelection(page);
  await selection.selectAll();
  const marked = await selection.marked();
  expect(marked).toContain("0 changed, 0 ticked");
  // Which the list beside it says of its folder.
  expect(marked).not.toContain("1 item");
});

test("after a text was closed with all of it selected nothing around it is marked", async ({ page }) => {
  writeText("closed.txt", linesOf("line", 300).join("\n"));
  const app = await openTexts(page);
  const text = await view(app, page, "closed.txt");
  await text.text.click();
  const selection = new BrowserSelection(page);
  await selection.selectAll();
  await expect.poll(() => selection.marked()).toContain("line 300");
  await text.text.press("Escape");
  await expect(text.text).toBeHidden();
  await app.left.click("closed.txt");
  await expect.poll(() => selection.marked()).toBe("");
});
