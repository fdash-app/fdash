import { expect, test } from "./fixtures/test.ts";
import { resetWorkRoot, writeSizedFile } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { ListColumns } from "./pages/list-columns.ts";

/**
 * Columns of the details list in a narrow panel: the Name keeps its width and whole columns leave,
 * the one the list is sorted by last; they come back as the panel widens.
 */

/** Some 20 letters, which the Name column has room for at its least width. */
const NAME = "gardening report.txt";

test.beforeEach(() => {
  resetWorkRoot();
  writeSizedFile("src", NAME, 2048);
});

test("columns leave a narrow panel and come back, the name stays whole", async ({ page }) => {
  const app = new FdashApp(page);
  const columns = new ListColumns(page);
  await app.open("/?path=/work/src");
  await columns.expectTitles("Name ▲", "Ext", "Size", "Modified");
  await app.splitter.press("Home");
  await columns.expectTitles("Name ▲", "Size");
  await columns.expectWhole(NAME);
  // What a column that left showed is still read out.
  await expect(app.left.row(NAME)).toHaveAccessibleDescription(/^2 KiB, .*\d{1,2}:\d{2}/);
  await app.splitter.press("Enter");
  await columns.expectTitles("Name ▲", "Ext", "Size", "Modified");
});

test("the column the list is sorted by leaves last", async ({ page }) => {
  const app = new FdashApp(page);
  const columns = new ListColumns(page);
  await app.open("/?path=/work/src");
  await app.press("Control+Alt+D");
  await columns.expectTitles("Name", "Ext", "Size", "Modified ▲");
  await app.splitter.press("Home");
  // At the least width of a panel the date does not fit beside the name.
  await columns.expectTitles("Name");
  await app.splitter.press("ArrowRight");
  await app.splitter.press("ArrowRight");
  await columns.expectTitles("Name", "Modified ▲");
  // Sorting is still reached when no title of the sorted column is there.
  await app.splitter.press("Home");
  await app.press("Control+Alt+S");
  await columns.expectTitles("Name", "Size ▲");
});

test("a narrow panel has its columns from the first drawing on", async ({ page }) => {
  const app = new FdashApp(page);
  const columns = new ListColumns(page);
  await app.open("/?path=/work/src");
  await app.splitter.press("Home");
  await columns.expectTitles("Name ▲", "Size");
  await columns.recordTitles();
  await app.reload();
  await columns.expectTitles("Name ▲", "Size");
  await columns.expectWhole(NAME);
  expect(await columns.recordedTitles()).toEqual(["Name ▲, Size"]);
});
