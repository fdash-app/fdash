import type { Page } from "@playwright/test";
import { UNIT_PX } from "../packages/ui-kit/src/density.ts";
import { expect, test } from "./fixtures/test.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { bottomOf, frameHeights, headerHeight } from "./pages/frame-heights.ts";

/**
 * The panels take the free height of the window and the function-key bar stays one row, whether or
 * not the reload notice is shown (the notice once decided which row stretched).
 */

async function expectPanelsFillTheWindow(page: Page, app: FdashApp): Promise<void> {
  const { viewport, panel, functionKeys } = await frameHeights(page, app);
  expect(panel).toBeGreaterThan(viewport * 0.75);
  expect(functionKeys).toBeLessThan(60);
}

test("the panels fill the window without the reload notice", async ({ page }) => {
  const app = new FdashApp(page);
  await app.open();
  await expect(app.reloadButton).toHaveCount(0);
  await expectPanelsFillTheWindow(page, app);
});

test("the panels fill the window with the reload notice", async ({ page }) => {
  const app = new FdashApp(page);
  await app.traffic.reportNewerServerBuild();
  await app.open();
  await expect(app.reloadButton).toBeVisible();
  await expectPanelsFillTheWindow(page, app);
});

test("the frame is measured in units: lines of 1, the bar of tabs 1.5", async ({ page }) => {
  const app = new FdashApp(page);
  await app.open();
  const { header, statusLine, functionKeys } = await frameHeights(page, app);
  expect({ header, statusLine, functionKeys }).toEqual({
    header: UNIT_PX.fine * 1.5,
    statusLine: UNIT_PX.fine,
    functionKeys: UNIT_PX.fine,
  });
});

test("in a narrow window with a mouse the shown tab reaches the path row", async ({ page }) => {
  const app = new FdashApp(page);
  await app.open();
  await app.resizeTo(700);
  await expect(app.single.activeTab).toBeVisible();
  expect(await headerHeight(page)).toBe(UNIT_PX.fine * 1.5);
  expect(await bottomOf(app.single.activeTab)).toBe(UNIT_PX.fine * 1.5);
});

/** The left or the right panel shows the active cursor, the other one the inactive cursor, no frames. */
async function expectActivePanel(app: FdashApp, side: "left" | "right"): Promise<void> {
  const [active, inactive] = side === "left" ? [app.left, app.right] : [app.right, app.left];
  await active.expectCursorDrawn("active");
  await inactive.expectCursorDrawn("inactive");
  await active.expectNoListFrame();
  await inactive.expectNoListFrame();
}

test("the active panel shows the active cursor after Tab, a reload and a click, and no frame", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await app.open();
  await app.left.list.focus();
  await expectActivePanel(app, "left");
  await app.press("Tab");
  await app.right.expectFocused();
  await expectActivePanel(app, "right");
  // After a reload the panel the app focuses draws the active cursor, the other one the inactive.
  await app.reload();
  await expect.poll(async () => (await app.left.hasFocus()) || (await app.right.hasFocus())).toBe(true);
  await expectActivePanel(app, (await app.left.hasFocus()) ? "left" : "right");
  // A click makes the other panel active the same way the keyboard does.
  await app.left.click("media");
  await app.left.expectFocused();
  await expectActivePanel(app, "left");
  await app.press("Tab");
  await expectActivePanel(app, "right");
});

test("a selected row keeps its selection colour under the cursor, and the cursor never deselects", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await app.open();
  await app.left.list.focus();
  await app.left.cursorTo("media");
  await app.press("Enter");
  await app.left.expectFolder("media");
  await app.left.expectCursor("Documents");
  await app.press("Insert", "Insert");
  await app.left.expectSelected(["Documents", "Movies"]);
  await app.left.expectCursor("Music");
  await app.press("ArrowUp");
  await app.left.expectCursor("Movies");
  await app.left.expectCursorDrawn("active");
  await app.left.expectSelectionColour("Movies", "Music");
  await app.press("ArrowDown", "ArrowDown", "End");
  await app.cursorToFirstEntry();
  await app.press("ArrowDown");
  await app.left.expectCursor("Movies");
  await app.left.expectSelected(["Documents", "Movies"]);
  await app.left.expectSelectionColour("Movies", "Music");
});
