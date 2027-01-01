import { test } from "./fixtures/test.ts";
import { FdashApp } from "./pages/fdash-app.ts";

/**
 * A menu of the app's frame closed without choosing gives the keyboard back to where it was before the menu
 * was opened (owner decision 2027-01-01): the file list after the mouse, the tab or button after the keys.
 */

test("after a right click on a tab and Escape the arrows move the list's cursor again", async ({ page }) => {
  const app = new FdashApp(page);
  await app.open("/?path=/work/src");
  await app.left.expectFolder("src");
  await app.left.click("a.txt");
  await app.left.openTabMenu("src");
  await app.press("Escape");
  await app.left.expectFocused();
  await app.press("ArrowDown");
  await app.left.expectCursor("b.txt");

  // The tab of the other panel activates it: the keyboard goes to that panel's list.
  await app.right.openTabMenu("Locations");
  await app.press("Escape");
  await app.right.expectFocused();

  // The app menu of the header, opened by the mouse.
  await app.left.click("b.txt");
  await app.header.openMenu();
  await app.press("Escape");
  await app.left.expectFocused();
});

test("a tab's menu opened by the keys gives the focus back to the tab", async ({ page }) => {
  const app = new FdashApp(page);
  await app.open("/?path=/work/src");
  await app.left.expectFolder("src");
  await app.header.focusLogo();
  await app.press("Tab");
  await app.left.expectTabFocused("src");
  await app.press("Shift+F10", "Escape");
  await app.left.expectTabFocused("src");
});
