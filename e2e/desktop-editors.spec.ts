import type { Page } from "@playwright/test";
import { writeLinesFiles } from "./fixtures/facts-files.ts";
import { expect, test } from "./fixtures/test.ts";
import { disableBuiltinEditor, enableEditor } from "./fixtures/work-root.ts";
import { DetachedWindow } from "./pages/detached-window.ts";
import { LinesInTab } from "./pages/editor-of-lines.ts";
import { FdashApp } from "./pages/fdash-app.ts";

/** "Edit" (F4) with an editor of a plugin, in a list, in a viewer's place and in a window of its own. */
const FILE = "a.lines";

async function openFolder(page: Page) {
  writeLinesFiles(3000, 500_001);
  const app = new FdashApp(page);
  await app.open();
  await app.left.goTo("/work/lines");
  await app.left.expectFocused();
  await app.left.cursorTo(FILE);
  return { app, file: new LinesInTab(page, FILE) };
}

test("without an editor there is no Edit, in the function keys or the menu, and F4 does nothing", async ({
  page,
  request,
}) => {
  await disableBuiltinEditor(request);
  const { app, file } = await openFolder(page);
  await expect(app.functionKey("View")).toBeVisible();
  await expect(app.functionKey("Edit")).toBeHidden();
  await app.left.list.press("F4");
  await app.left.list.press("Shift+F10");
  await app.menus.expectNoItem("File actions", "Edit");
  await expect(file.screen.root).toBeHidden();
});

test("F4 opens the editor from the list, and F4 goes back to it", async ({ page, request }) => {
  await enableEditor(request);
  const { app, file } = await openFolder(page);
  await expect(app.functionKey("Edit")).toBeEnabled();
  await app.left.list.press("F4");
  await file.expectEdited(1);
  await file.edited.press("F4");
  await app.left.expectFocused();
});

test("viewer and editor take each other's place at the same line", async ({ page, request }) => {
  await enableEditor(request);
  const { app, file } = await openFolder(page);
  await app.left.list.press("F3");
  await file.expectViewed(1);
  await file.viewed.text.press("PageDown");
  await expect.poll(() => file.viewed.firstLine()).toBeGreaterThan(1);
  const seen = await file.viewed.restingLine();

  await file.viewed.text.press("F4");
  await file.expectEdited(seen);
  await file.edited.press("PageDown");
  await expect.poll(() => file.edited.line()).toBeGreaterThan(seen);
  const edited = await file.edited.line();

  await file.edited.press("F3");
  await file.expectViewed(edited);
  await file.viewed.text.press("F3");
  await app.left.expectFocused();
});

test('"Open with" lists viewers and editors apart', async ({ page, request }) => {
  await enableEditor(request);
  const { app, file } = await openFolder(page);
  await app.left.list.press("Shift+F10");
  await app.menus.choose("File actions", "Open with…");
  await app.viewers.expectGroup(FILE, "Viewers", ["Lines"]);
  await app.viewers.expectGroup(FILE, "Editors", ["Line editor"]);
  await app.viewers.choose(FILE, "Line editor");
  await file.expectEdited(1);
});

test("a viewer in a window of its own gives its place to the editor", async ({ page, request }) => {
  await enableEditor(request);
  const { app, file } = await openFolder(page);
  await app.left.list.press("F3");
  await file.expectViewed(1);
  const window = await DetachedWindow.open(app, page, FILE);
  const detached = new LinesInTab(window.page, FILE);
  await detached.expectViewed(1);
  await detached.viewed.text.press("F4");
  await detached.expectEdited(1);
  await detached.edited.press("F3");
  await detached.expectViewed(1);
});
