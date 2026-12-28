import { rememberedOn } from "./fixtures/remembered-screens.ts";
import { expect, test } from "./fixtures/test.ts";
import { HUGE_LINES, hugeLine, writeHugeText } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { LargeText } from "./pages/large-text.ts";
import { expectRowFits } from "./pages/viewer-find.ts";

const HUGE = "huge.txt";

test("a large text file on a phone: the bar, a line and the options by finger", async ({ page }) => {
  writeHugeText();
  const app = new FdashApp(page);
  await app.open();
  await app.single.goTo("/work/texts");
  await app.single.tapRow(HUGE);
  await app.viewers.expectOpen(HUGE, "Text viewer");
  const text = new LargeText(page, HUGE);
  await text.expectFirstLine(1);

  await text.dragBarByFinger(0.5);
  await text.expectPosition(40, 60);
  await text.expectFirstLineIn(0.4 * HUGE_LINES, 0.6 * HUGE_LINES);

  await text.switch("Numbers");
  await text.expectNumbered();
  await text.button("Go to").tap();
  const panel = text.panel("Go to line");
  await text.expectNotZoomedInto(panel.field);
  await panel.field.fill(String(HUGE_LINES));
  await panel.button("Go").tap();
  await expect(panel.row).toBeHidden();
  await text.expectLastRow(hugeLine(HUGE_LINES));

  await text.button("Find").tap();
  const find = text.panel("Find");
  await expect(panel.row).toBeHidden();
  await text.expectNotZoomedInto(find.field);
  await find.field.fill("line 100000");
  await find.field.press("Enter");
  await expect(find.outcome).toHaveText("1 of 1");
  await text.expectLineSeen(100_000);
  await find.button("Close").tap();
  await expect(find.row).toBeHidden();
});

test("keys scroll the text after a tap in its bar, and never go to another tab", async ({ page }) => {
  writeHugeText();
  const app = new FdashApp(page);
  await app.open();
  await app.single.goTo("/work/texts");
  await app.single.tapRow(HUGE);
  const text = new LargeText(page, HUGE);
  await text.expectFirstLine(1);
  for (const place of [text.button("Find"), text.text]) {
    await place.press("ArrowRight");
    await place.press("Home");
    await text.expectFirstLine(1);
    await place.press("PageDown");
    await text.expectFirstLineIn(5, 100);
    await expect(text.text).toBeInViewport({ ratio: 0.9 });
  }
});

test("what came of Find and Go to line can be read on a narrow phone and on a tablet", async ({ page }) => {
  writeHugeText();
  const app = new FdashApp(page);
  await app.open();
  await app.single.goTo("/work/texts");
  await app.single.tapRow(HUGE);
  await app.viewers.expectOpen(HUGE, "Text viewer");
  const text = new LargeText(page, HUGE);
  const [find, line] = [text.panel("Find"), text.panel("Go to line")];
  for (const width of [320, 375, 412, 1024, 1400]) {
    await app.resizeTo(width);
    await text.button("Go to").tap();
    await line.field.fill("999999");
    await line.field.press("Enter");
    await expect(line.outcome).toHaveText(/lines\.$/);
    await expectRowFits(line);
    await line.field.fill("100");
    await line.button("Go").tap();
    await expect(line.row).toBeHidden();
    await text.expectFirstLine(100);
    await text.button("Find").tap();
    for (const [typed, outcome] of [
      ["no such text", "Not found"],
      ["line", "100 of 150,000"],
    ] as const) {
      await find.field.fill(typed);
      const place = await text.text.boundingBox();
      await find.field.press("Enter");
      await expect(find.outcome).toHaveText(outcome);
      await expectRowFits(find);
      // What is said does not move the text.
      expect(await text.text.boundingBox()).toEqual(place);
    }
    await find.button("Close").tap();
    await app.expectNoPageOverflow();
  }
});

test("how the user likes texts on a phone is remembered for phones only", async ({ page, request }) => {
  writeHugeText();
  const app = new FdashApp(page);
  await app.open();
  await app.single.goTo("/work/texts");
  await app.single.tapRow(HUGE);
  const text = new LargeText(page, HUGE);
  await text.expectFirstLine(1);
  await text.switch("Wrap");
  await text.expectSwitched("Wrap", false);
  await expect.poll(() => rememberedOn(request, "text-viewer")).toEqual(["phone"]);
  await page.reload();
  await text.expectFirstLine(1);
  await text.expectSwitched("Wrap", false);
});
