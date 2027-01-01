import { existsSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "./fixtures/test.ts";
import { resetWorkRoot, WORK_ROOT } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { expectLinkMark, linkInWorkRoot, linkOutsideStorage, shortcutInWorkRoot } from "./pages/link-rows.ts";
import { TextEditorPage } from "./pages/text-editor.ts";

/** A link behaves as what it leads to: a folder is entered, a file is opened; one that leads nowhere says so. */

test.beforeEach(() => {
  resetWorkRoot();
  linkInWorkRoot("dst", "src/to-dst");
  linkInWorkRoot("missing", "src/broken");
});

test("a link to a folder stands among the folders, is entered, and takes what is copied to it", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await app.open("/?path=/work/src");
  await app.left.expectParentRowFirst();
  // Windows says of the link to nothing that it is a folder, so it stands before this one there.
  await app.left.expectRowAt(process.platform === "win32" ? 2 : 1, "to-dst");
  const row = app.left.row("to-dst");
  await expect(row).toHaveAccessibleDescription(/^link to a folder/);
  await expectLinkMark(row, true);
  await app.left.openWithDoubleClick("to-dst");
  await app.left.expectFolder("to-dst");
  await expect(app.left.row("c.txt")).toBeVisible();
  // The other panel shows the folder of the link; F5 copies into it.
  await app.press("Tab");
  await app.right.goTo("/work/src");
  await app.left.click("c.txt");
  await app.right.click("a.txt");
  await app.press("F5", "Enter");
  await expect.poll(() => existsSync(join(WORK_ROOT, "dst", "a.txt"))).toBe(true);
});

test("a linked folder in no root is entered, a text in it opens, and up goes to the folder of the link", async ({
  page,
}) => {
  linkOutsideStorage("src/away", "far.txt");
  const app = new FdashApp(page);
  await app.open("/?path=/work/src");
  await app.left.openWithDoubleClick("away");
  await app.left.expectFolder("away");
  await app.left.click("far.txt");
  await app.press("Enter");
  await app.viewers.expectOpen("far.txt", "Text viewer");
  await app.press("Escape");
  await app.left.openWithDoubleClick("Parent folder");
  await app.left.expectFolder("src");
});

test("Enter on a link that leads nowhere says so and stays in the folder", async ({ page }) => {
  // eslint-disable-next-line playwright/no-skipped-test -- on Windows a link says itself that it is a folder.
  test.skip(process.platform === "win32", "a link to a folder that is gone is told as a folder on Windows");
  const app = new FdashApp(page);
  await app.open("/?path=/work/src");
  const row = app.left.row("broken");
  await expect(row).toHaveAccessibleDescription(/^link, /);
  await expectLinkMark(row, false);
  await app.left.click("broken");
  await app.press("Enter");
  await app.messages.expectInfo("This link leads nowhere fdash can open");
  await app.left.expectFolder("src");
});

test("a link to a file opens in its viewer, and in the editor to be read", async ({ page }) => {
  // eslint-disable-next-line playwright/no-skipped-test -- a link to a file needs rights on Windows; Linux and CI run it.
  test.skip(process.platform === "win32", "a link to a file needs rights on Windows");
  linkInWorkRoot("src/a.txt", "src/to-a.txt", "file");
  const app = new FdashApp(page);
  await app.open("/?path=/work/src");
  const row = app.left.row("to-a.txt");
  await expect(row).toHaveAccessibleDescription(/^link to a file/);
  await expectLinkMark(row, true);
  await app.left.click("to-a.txt");
  await app.press("Enter");
  await app.viewers.expectOpen("to-a.txt", "Text viewer");
  await app.press("Escape");
  await app.left.click("to-a.txt");
  await app.press("F4");
  await new TextEditorPage(page, "to-a.txt").expectNote("This file cannot be changed here.");
});

test("Enter on a shortcut to a folder goes to that folder; the shortcut stays a file", async ({ page }) => {
  shortcutInWorkRoot("dst", "src/dst.lnk");
  const app = new FdashApp(page);
  await app.open("/?path=/work/src");
  await expect(app.left.row("dst.lnk")).toHaveAccessibleDescription(/^shortcut to a folder, /);
  await app.left.click("dst.lnk");
  await app.press("Enter");
  await app.left.expectFolder("dst");
});

test("on Windows a link to a folder that is gone says so when it is opened", async ({ page }) => {
  // eslint-disable-next-line playwright/no-skipped-test -- elsewhere such a link is told as leading nowhere.
  test.skip(process.platform !== "win32", "only Windows tells such a link as a folder");
  const app = new FdashApp(page);
  await app.open("/?path=/work/src");
  await app.left.click("broken");
  await app.press("Enter");
  await expect(app.left.listError).toHaveText(
    /^Cannot show this folder\s*The item does not exist \(any more\)\.$/,
  );
});
