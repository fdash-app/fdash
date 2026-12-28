import { expect, test } from "./fixtures/test.ts";
import { hugeLine, writeText } from "./fixtures/work-root.ts";
import { BrowserSelection } from "./pages/browser-selection.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { LargeText } from "./pages/large-text.ts";

test("Select all of the phone selects all of the file, and marks nothing but its lines", async ({ page }) => {
  const lines = Array.from({ length: 60_000 }, (_, index) => `${hugeLine(index + 1)}\n`).join("");
  writeText("log.txt", lines);
  const app = new FdashApp(page);
  await app.open();
  await app.single.goTo("/work/texts");
  await app.single.tapRow("log.txt");
  const text = new LargeText(page, "log.txt");
  await text.expectFirstLine(1);
  await text.text.tap();
  const selection = new BrowserSelection(page);
  await selection.selectAll();
  await expect.poll(() => text.copied()).toBe(lines);
  const marked = (await selection.marked()).trimEnd();
  expect(marked.startsWith(hugeLine(1))).toBe(true);
  expect(lines.startsWith(marked)).toBe(true);

  await selection.drag(text.text, { x: 0.5, y: 1.03 });
  const dragged = (await selection.marked()).trimEnd();
  expect(dragged.length).toBeGreaterThan(20);
  expect(lines).toContain(dragged);
});
