import { rmSync } from "node:fs";
import { join } from "node:path";
import { writeOrderedImages } from "./fixtures/media-files.ts";
import { expect, test } from "./fixtures/test.ts";
import { patchSettings, WORK_ROOT } from "./fixtures/work-root.ts";
import { DetachedWindow } from "./pages/detached-window.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { ImageViewerPage } from "./pages/image-viewer.ts";
import { WindowFocus } from "./pages/window-focus.ts";

/**
 * Next and Previous in the image viewer go through the images as the list it was opened from shows them (plugin API
 * 0.6.2, `viewer.neighbours`): in its order and with its hidden files. The filter's case is in `desktop-filter.spec.ts`.
 */

/** The images in `/work/order`, `name` open in the viewer beside the list. */
async function view(app: FdashApp, name: string, sort?: "Size" | "Modified"): Promise<void> {
  writeOrderedImages();
  await app.open();
  await app.left.goTo("/work/order");
  await app.left.expectFolder("order");
  if (sort !== undefined) {
    await app.left.sortBy(sort);
    await app.left.expectSortedBy(sort, "asc");
  }
  await app.left.cursorTo(name);
  await app.left.list.press("F3");
}

/** Steps with Page Down from the image shown to the last one. */
async function expectSteps(viewer: ImageViewerPage, names: readonly string[]): Promise<void> {
  for (const [index, name] of names.entries()) {
    await expect(viewer.position).toHaveText(`${index + 1} of ${names.length} · ${name}`);
    if (index < names.length - 1) await viewer.press("PageDown");
  }
  await expect(viewer.button("Next image")).toBeDisabled();
}

test("the images follow in the order of a list sorted by size or by date", async ({ page }) => {
  const app = new FdashApp(page);
  await view(app, "b.png", "Size");
  const viewer = new ImageViewerPage(page);
  await expectSteps(viewer, ["b.png", "a.png", "c.png"]);
  await app.left.expectCursor("c.png");
  await viewer.press("Escape");
  await app.left.sortBy("Modified");
  await app.left.expectSortedBy("Modified", "asc");
  await app.left.cursorTo("c.png");
  await app.left.list.press("F3");
  await expectSteps(viewer, ["c.png", "a.png", "b.png"]);
  await viewer.press("Home");
  await expect(viewer.position).toHaveText("1 of 3 · c.png");
  await expect(viewer.button("Previous image")).toBeDisabled();
});

test("an open viewer follows its list: the image keeps its place in the new order, with hidden files too", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await view(app, "b.png");
  const viewer = new ImageViewerPage(page);
  await expect(viewer.position).toHaveText("2 of 3 · b.png");
  await app.left.sortBy("Size");
  await expect(viewer.position).toHaveText("1 of 3 · b.png");
  await app.left.list.press("Alt+h");
  await expect(viewer.position).toHaveText("1 of 4 · b.png");
  await viewer.button("Next image").click();
  await expect(viewer.position).toHaveText("2 of 4 · .d.png");
  await app.left.expectCursor(".d.png");
});

test("presses in a row are all taken", async ({ page }) => {
  const app = new FdashApp(page);
  await view(app, "b.png", "Size");
  const viewer = new ImageViewerPage(page);
  await expect(viewer.position).toHaveText("1 of 3 · b.png");
  await viewer.press("PageDown");
  await viewer.press("PageDown");
  await viewer.press("PageUp");
  await viewer.press("PageDown");
  await expect(viewer.position).toHaveText("3 of 3 · c.png");
});

test("when the image shown and the next one are deleted, the steps lead to those that are left", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await view(app, "a.png");
  await app.left.list.press("Alt+h");
  const viewer = new ImageViewerPage(page);
  const focus = new WindowFocus(page);
  // By name with the hidden one first: .d.png, a.png, b.png, c.png.
  await expect(viewer.position).toHaveText("2 of 4 · a.png");
  await focus.lose();
  for (const name of ["a.png", "b.png"]) rmSync(join(WORK_ROOT, "order", name));
  await focus.regain();
  await expect(viewer.position).toHaveText("2 of 3 · a.png");
  await viewer.button("Next image").click();
  await expect(viewer.position).toHaveText("2 of 2 · c.png");
  await expect(viewer.button("Next image")).toBeDisabled();
  await viewer.press("PageUp");
  await expect(viewer.position).toHaveText("1 of 2 · .d.png");
});

test("without its list the viewer goes by the settings for new tabs", async ({ page, request }) => {
  const app = new FdashApp(page);
  await view(app, "b.png");
  const viewer = new ImageViewerPage(page);
  await expect(viewer.position).toHaveText("2 of 3 · b.png");
  // The tab has an order of its own, so it does not take the new default.
  await app.left.sortBy("Name");
  await expect(viewer.position).toHaveText("2 of 3 · b.png");
  await patchSettings(request, { defaultSort: { key: "mtime", dir: "asc" }, showHidden: true });
  await app.left.goTo("/work");
  await expect(viewer.position).toHaveText("4 of 4 · b.png");
  await viewer.button("Previous image").click();
  await expect(viewer.position).toHaveText("3 of 4 · .d.png");
});

test.describe("in a window of its own", () => {
  // The app's window looks at times whether the other one is still there.
  test.use({ realClock: true });

  test("the viewer goes by the settings for new tabs", async ({ page }) => {
    const app = new FdashApp(page);
    await view(app, "b.png", "Size");
    await expect(new ImageViewerPage(page).position).toHaveText("1 of 3 · b.png");
    const window = await DetachedWindow.open(app, page, "b.png");
    await expect(new ImageViewerPage(window.page).position).toHaveText("2 of 3 · b.png");
  });
});
