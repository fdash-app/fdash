import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "./fixtures/test.ts";
import { resetWorkRoot, WORK_ROOT } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { InlineRenameEditor } from "./pages/inline-rename.ts";
import { ListColumns } from "./pages/list-columns.ts";

/**
 * The Name column beside the column of extensions (owner decision 2027-01-01, brief 11.6): it leaves the
 * extension out while that column stands, and shows the whole name when it does not.
 */

test.beforeEach(() => {
  resetWorkRoot();
  for (const name of ["report.txt", "a.tar.gz", ".gitignore"]) {
    writeFileSync(join(WORK_ROOT, "src", name), "x");
  }
  mkdirSync(join(WORK_ROOT, "src", "photos.2024"), { recursive: true });
});

test("the Name leaves the extension to its column and is whole where that column is gone", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const columns = new ListColumns(page);
  const editor = new InlineRenameEditor(app.left);
  await app.open("/?path=/work/src");
  await columns.expectTitles("Name ▲", "Ext", "Size", "Modified");
  const dated = expect.stringMatching(/\d/) as unknown as string;
  await columns.expectCells("report.txt", "report", "txt", "1 B", dated);
  await columns.expectCells("a.tar.gz", "a.tar", "gz", "1 B", dated);
  await columns.expectCells(".gitignore", ".gitignore", "", "1 B", dated);
  await columns.expectCells("photos.2024", "photos.2024", "", "", dated);

  // Rename edits the whole name, the part before the extension selected.
  await app.left.click("report.txt");
  await app.press("F2");
  await editor.expectSelection("report.txt", "report.txt", "report");
  await app.press("Escape");

  await app.splitter.press("Home");
  await columns.expectTitles("Name ▲", "Size");
  await columns.expectCells("report.txt", "report.txt", "1 B");
  await columns.expectCells("a.tar.gz", "a.tar.gz", "1 B");
});
