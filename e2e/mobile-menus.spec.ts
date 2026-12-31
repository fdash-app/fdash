import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { shown } from "./fixtures/shown-path.ts";
import { expect, test } from "./fixtures/test.ts";
import { WORK_ROOT } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";

/**
 * Brief 11.7 items 8, 9 and 12 on a phone: dragging the selection onto a tab, the tab menu and the
 * path bar menu opened by a long-press.
 */

test("drags the selection onto a tab and copies it there", async ({ page }) => {
  const app = new FdashApp(page);
  await app.recordVibrations();
  await app.openSingle();
  await app.single.goTo("/work/dst");
  await app.single.expectFolder("dst");
  await app.single.newTab();
  await app.single.goTo("/work/src");
  await app.single.expectFolder("src");

  await app.single.longPressRow("a.txt");
  await app.single.tapRowIcon("b.txt");
  await app.single.expectSelected(["a.txt", "b.txt"]);
  // A long-press on a selected item starts the drag; a tab of the strip takes the drop.
  await app.touchDrag.toTab("b.txt", "dst");
  await app.touchDrag.expectMenu(["Copy here", "Move here", "Cancel"], "Copy here");
  await app.touchDrag.choose("Copy here");
  await expect.poll(() => existsSync(join(WORK_ROOT, "dst", "b.txt"))).toBe(true);
  expect(readFileSync(join(WORK_ROOT, "dst", "a.txt"), "utf8")).toBe("A");
  // Haptic feedback on entering selection mode and on the drop.
  await app.expectVibrations(2);
});

test("a long-press on a tab header opens the tab menu", async ({ page }) => {
  const app = new FdashApp(page);
  await app.openSingle();
  await app.single.goTo("/work/src");
  await app.single.expectFolder("src");
  await app.single.longPressTab("src");
  await app.menus.expectFirstEntries("Tab src", [
    "Close tab",
    "Close more",
    "---",
    "Move tab",
    "Duplicate tab",
    "Lock tab",
    "---",
  ]);
  // Both panels have one tab: nothing more to close.
  await app.menus.expectDisabled("Tab src", "Close more");
  // A submenu takes the sheet; its back row returns to the menu.
  await app.menus.openSubmenu("Tab src", "Move tab", "tap");
  await app.menus.expectItems("Move tab", ["To other panel", "Copy to other panel", "Left", "Right"]);
  await app.menus.backRow("Move tab").tap();
  await app.menus.expectOpen("Tab src");
  await app.press("Escape");
  await app.menus.expectClosed("Tab src");

  await app.single.longPressTab("Locations");
  // The second panel's only tab can be closed too: a new tab on the roots takes its place.
  await app.menus.choose("Tab Locations", "Close tab");
  await app.menus.expectClosed("Tab Locations");
  await app.single.expectTabNames(["src", "Locations"]);

  await app.single.longPressTab("src");
  await app.menus.choose("Tab src", "Duplicate tab");
  await app.single.expectTabNames(["src", "src", "Locations"]);
});

test("a long-press on the path bar offers to edit or copy the path", async ({ page }) => {
  const app = new FdashApp(page);
  await app.allowClipboard();
  await app.openSingle();
  await app.single.goTo("/work/src");
  await app.single.expectFolder("src");
  await app.single.longPressPathBar();
  await app.menus.expectItems("Path", ["Edit path", "Copy path"]);
  await app.single.checks.expectTouchTargets(app.menus.items("Path"));
  await app.menus.choose("Path", "Edit path");
  await expect(app.single.pathField).toHaveValue(shown("/work/src"));
  await app.press("Escape");
  await app.single.longPressPathBar();
  await app.menus.choose("Path", "Copy path");
  await expect(app.notice).toHaveText("Path copied.");
  await app.expectClipboardText(shown("/work/src"));
  // The ⋮ button at the end of the breadcrumb row opens the same menu.
  await app.single.openPathMenu();
  await app.menus.expectItems("Path", ["Edit path", "Copy path"]);
  await app.menus.close("Path");
});
