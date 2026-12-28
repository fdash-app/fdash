import type { Page } from "@playwright/test";
import { expect, test } from "./fixtures/test.ts";
import { hugeLine, writeText } from "./fixtures/work-root.ts";
import { BrowserSelection } from "./pages/browser-selection.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { waitFrames } from "./pages/frames.ts";
import { LargeText } from "./pages/large-text.ts";
import { boxOf, TextHandles, WITH_HANDLES } from "./pages/text-handles.ts";
import { Touch } from "./pages/touch.ts";

test.use(WITH_HANDLES);

const LINES = 60_000;
const all = Array.from({ length: LINES }, (_, index) => `${hugeLine(index + 1)}\n`).join("");

async function openFile(page: Page, content: string): Promise<LargeText> {
  writeText("handles.txt", content);
  const app = new FdashApp(page);
  await app.open();
  await app.single.goTo("/work/texts");
  await app.single.tapRow("handles.txt");
  const text = new LargeText(page, "handles.txt");
  await expect(text.text).toBeVisible();
  return text;
}

async function open(page: Page, content: string): Promise<LargeText> {
  const text = await openFile(page, content);
  await text.expectFirstLine(1);
  return text;
}

/** The height of a row in the middle of a text that is all in sight. */
const MIDDLE = 110;

const EDGES = [
  { edge: "bottom", end: "last", step: 15 },
  { edge: "top", end: "first", step: -15 },
] as const;

const OTHER = { first: "last", last: "first" } as const;
/** Where the line with an end is among those marked. */
const FAR = { first: 0, last: -1 } as const;

for (const { edge, end, step } of EDGES)
  test(`a handle dragged beyond the ${edge} of a text scrolls it line by line`, async ({ page }) => {
    const text = await open(page, all);
    // Far from both ends of what is loaded.
    await text.dragBarByFinger(0.5);
    const box = await boxOf(text.text);
    const handles = new TextHandles(page);
    const selection = new BrowserSelection(page);
    await handles.selectWord(text.text);
    const linesOf = async () => (await selection.marked()).split("\n").length;
    const inSight = Math.floor(box.height / 2 / 20);

    // From the middle to 60 pixels beyond the edge.
    const steps = Math.ceil((box.height / 2 + 60) / Math.abs(step));
    const middle = box.y + box.height / 2;
    await handles.drag(
      end,
      Array.from({ length: steps }, (_, index) => middle + (index + 1) * step),
    );
    await waitFrames(page, 4);
    const beyond = await linesOf();
    expect(beyond).toBeGreaterThan(inSight);
    expect(beyond).toBeLessThan(inSight + 60);

    // Also after the finger waited there, and nothing is written meanwhile: neither what was copied nor by a keyboard.
    const shown = await text.copied();
    await page.clock.runFor(5000);
    await selection.paste();
    await page.keyboard.insertText("written");
    expect(await text.copied()).toBe(shown);
    const further = middle + Math.sign(step) * (box.height / 2 + 60);
    await handles.drag(end, [further, further + step, further]);
    await waitFrames(page, 4);
    const waited = await linesOf();
    expect(waited).toBeGreaterThan(beyond);
    expect(waited).toBeLessThan(beyond + 60);
    const copied = await text.copied();
    expect(copied.split("\n")).toHaveLength(waited);
    expect(all).toContain(copied);
  });

for (const { end, step } of EDGES)
  test(`after Select all of the phone the ${end} handle is at the text and can be dragged`, async ({
    page,
  }) => {
    const lines = Array.from({ length: 12 }, (_, index) => hugeLine(index + 1)).join("\n");
    const text = await open(page, lines);
    const handles = new TextHandles(page);
    const selection = new BrowserSelection(page);
    await handles.selectWord(text.text, MIDDLE);
    await selection.selectAll();
    // Not by a copy: a key takes the handles away.
    await expect.poll(() => selection.marked()).toBe(lines);
    const box = await boxOf(text.text);
    await handles.drag(
      end,
      [2, 1, 0].map((left) => box.y + MIDDLE + left * step),
    );
    await expect.poll(() => selection.marked()).not.toBe(lines);
    const copied = await text.copied();
    expect(copied.length).toBeGreaterThan(40);
    expect(lines).toContain(copied);
  });

/** Marks from the middle of the file to beyond an edge, and goes back to where that began. */
async function markBeyond(page: Page, { end, step }: (typeof EDGES)[number], moves: number) {
  const text = await open(page, all);
  await text.dragBarByFinger(0.5);
  const box = await boxOf(text.text);
  const middle = box.y + box.height / 2;
  const handles = new TextHandles(page);
  const selection = new BrowserSelection(page);
  await handles.selectWord(text.text);
  const beyond = middle + Math.sign(step) * (box.height / 2 + 200);
  const steps = Array.from({ length: moves }, (_, index) => beyond + (index % 2) * step);
  await handles.drag(end, [middle + step * 5, middle + step * 15, ...steps]);
  const marked = async () => (await selection.marked()).split("\n");
  const before = await marked();
  expect(before.length).toBeGreaterThan(40);
  await handles.scrollTo(OTHER[end], text.text);
  await page.clock.runFor(1000);
  /** The handle in sight, by so many rows or so. */
  const dragOther = async (rows: number, rest = 2000) => {
    await handles.drag(OTHER[end], [middle + (rows * 20) / 2, middle + rows * 20]);
    await page.clock.runFor(rest);
  };
  return { text, handles, marked, before, dragOther };
}

for (const place of EDGES)
  for (const [far, moves] of [
    ["out of sight", 6],
    ["far away", 240],
  ] as const)
    test(`the ${place.end} end stays when it is ${far} beyond the ${place.edge} and the other one is dragged`, async ({
      page,
    }) => {
      const { text, marked, before, dragOther } = await markBeyond(page, place, moves);
      await dragOther(4 * Math.sign(place.step));
      await expect.poll(async () => (await marked()).length).toBeLessThan(before.length);
      const after = await marked();
      expect(after.at(FAR[place.end])).toBe(before.at(FAR[place.end]));
      expect(after.length).toBeGreaterThan(before.length - 12);
      expect(await text.copied()).toBe(after.join("\n"));
    });

test("what is copied while the handle still moves reaches to the far end", async ({ page }) => {
  const { text, marked, before, dragOther } = await markBeyond(page, EDGES[0], 240);
  let copied = "";
  await new Touch(page).onStoppedClock(async () => {
    await dragOther(4, 0);
    copied = await text.copied();
  });
  const lines = copied.split("\n");
  expect(lines.length).toBeLessThan(before.length);
  expect(lines.length).toBeGreaterThan(before.length - 12);
  expect(lines.at(-1)).toBe(before.at(-1));
  expect(await marked()).toEqual(lines);
});

test("a tap on what is marked brings back the handles that went with a far end", async ({ page }) => {
  const { text, handles, marked, before, dragOther } = await markBeyond(page, EDGES[0], 240);
  await dragOther(4);
  const after = await marked();
  await handles.scrollTo("first", text.text);
  await handles.tap(text.text);
  await dragOther(8);
  const again = await marked();
  expect(again.length).toBeLessThan(after.length);
  expect(again.at(-1)).toBe(before.at(-1));
});

const SIDES = [
  { side: "left", dragged: "last", scrolled: 1200, by: 20 },
  { side: "right", dragged: "first", scrolled: 0, by: -20 },
] as const;

for (const { side, dragged, scrolled, by } of SIDES)
  test(`in a long line an end that is out at the ${side} stays when the other one is dragged`, async ({
    page,
  }) => {
    const words = (line: number) =>
      Array.from({ length: 150 }, (_, word) => String(line * 1000 + word).padStart(5, "0")).join(" ");
    const lines = Array.from({ length: 60 }, (_, line) => words(line)).join("\n");
    const text = await openFile(page, lines);
    await text.switch("Wrap");
    const handles = new TextHandles(page);
    const selection = new BrowserSelection(page);
    await handles.selectWord(text.text);
    for (const left of [300, 600, 900, 1200]) {
      await handles.dragBy(
        "last",
        [100, 200, 280].map((x) => ({ x, y: 0 })),
      );
      await handles.scrollAcross(text.text, left);
      await page.clock.runFor(1000);
    }
    await handles.scrollAcross(text.text, scrolled);
    await page.clock.runFor(1000);
    const before = await selection.marked();
    expect(before.length).toBeGreaterThan(100);
    expect(before).not.toContain("\n");

    await handles.dragBy(dragged, [
      { x: 5, y: by },
      { x: 10, y: 2 * by },
    ]);
    const copied = await text.copied();
    await page.clock.runFor(2000);
    expect(await selection.marked()).toBe(copied);
    expect(copied.split("\n")).toHaveLength(3);
    // The far end is where it was.
    expect({ first: copied.slice(-10), last: copied.slice(0, 10) }[dragged]).toBe(
      { first: before.slice(-10), last: before.slice(0, 10) }[dragged],
    );
  });
