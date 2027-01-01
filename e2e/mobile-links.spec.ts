import { expect, test } from "./fixtures/test.ts";
import { resetWorkRoot } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { expectLinkMark, linkInWorkRoot, shortcutInWorkRoot } from "./pages/link-rows.ts";

/** A tap on a link to a folder enters it. */

test.beforeEach(() => {
  resetWorkRoot();
  linkInWorkRoot("dst", "src/to-dst");
});

test("a tap on a link to a folder enters it", async ({ page }) => {
  const app = new FdashApp(page);
  await app.open("/?path=/work/src");
  const row = app.single.row("to-dst");
  await expect(row).toHaveAccessibleDescription(/^link to a folder/);
  await expectLinkMark(row, true);
  await app.any.openRow("to-dst");
  await app.any.expectFolder("to-dst");
});

test("a tap on a shortcut to a folder goes to that folder", async ({ page }) => {
  shortcutInWorkRoot("dst", "src/dst.lnk");
  const app = new FdashApp(page);
  await app.open("/?path=/work/src");
  await app.any.openRow("dst.lnk");
  await app.any.expectFolder("dst");
});
