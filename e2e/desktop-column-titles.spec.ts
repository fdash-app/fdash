import { expect, test } from "./fixtures/test.ts";
import { resetWorkRoot, writeManyFiles, writeSizedFile } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { ListColumns } from "./pages/list-columns.ts";

/** The titles of the details list's columns stand over their cells, with and without a scrollbar of the list. */

// A headless browser hides scrollbars unless told otherwise, and one takes a part of the rows' width.
test.use({ launchOptions: { ignoreDefaultArgs: ["--hide-scrollbars"] } });

test.beforeEach(() => resetWorkRoot());

for (const { list, files } of [
  { list: "without a scrollbar", files: 0 },
  { list: "with a scrollbar", files: 200 },
]) {
  test(`each title stands over its cells in a list ${list}`, async ({ page }) => {
    // The smallest and the oldest of the files, so it stays near the top however the list is sorted.
    writeSizedFile("src", "aaa.txt", 0);
    writeManyFiles("src", files);
    const app = new FdashApp(page);
    const columns = new ListColumns(page);
    await app.open("/?path=/work/src");
    await columns.expectTitles("Name ▲", "Ext", "Size", "Modified");
    // Each column is sorted by in turn, so its arrow stands beside it.
    for (const key of ["Control+Alt+E", "Control+Alt+S", "Control+Alt+D", "Control+Alt+N"]) {
      await app.press(key);
      await expect
        .poll(() => columns.titleOffsets("aaa.txt"))
        .toEqual({ Name: 0, Ext: 0, Size: 0, Modified: 0 });
    }
  });
}
