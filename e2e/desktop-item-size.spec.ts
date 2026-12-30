import { expect, test } from "./fixtures/test.ts";
import { patchSettings, resetWorkRoot, writeManyFiles } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { ItemRows } from "./pages/item-rows.ts";

/** The setting "Size of items": the rows of the file lists with a mouse (owner decision 2026-12-30). */

test.beforeEach(() => resetWorkRoot());

test("the smallest size makes the rows lower and stays after a reload", async ({ page }) => {
  const app = new FdashApp(page);
  const rows = new ItemRows(page);
  await app.open("/?path=/work/src");
  await rows.expectHeight("a.txt", 28);
  await app.openSettings();
  await app.settings.chooseItemSize("Smallest");
  await app.press("Escape");
  await rows.expectHeight("a.txt", 18);
  await app.reload();
  await rows.expectHeight("a.txt", 18);
});

test("the cursor's row stays in view when the size changes", async ({ page, request }) => {
  writeManyFiles("src", 200);
  const app = new FdashApp(page);
  const rows = new ItemRows(page);
  await app.open("/?path=/work/src");
  await app.press("End");
  const last = await app.left.cursor();
  await rows.expectInView(last);
  await patchSettings(request, { itemSize: "smallest" });
  await rows.expectHeight(last, 18);
  await rows.expectInView(last);
  await patchSettings(request, { itemSize: "small" });
  await rows.expectHeight(last, 28);
  await rows.expectInView(last);
  expect(last).not.toBe("a.txt");
});
