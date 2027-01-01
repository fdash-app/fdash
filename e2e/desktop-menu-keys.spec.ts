import { test } from "./fixtures/test.ts";
import { FdashApp } from "./pages/fdash-app.ts";

/** A menu reached by the mouse and left for the keys: the keys go on from the item the mouse was at. */

test("Escape out of a submenu goes back to its item, the arrows go on from it, a second one closes the menu", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await app.open("/?path=/work/src");
  await app.left.expectFolder("src");
  // A second tab, on another folder, so that there is something to close.
  await app.press("Alt+t");
  await app.left.goTo("/work/dst");
  await app.left.expectFolder("dst");
  await app.left.openTabMenu("src");
  await app.menus.openSubmenu("Tab src", "Close more", "hover");
  await app.press("Escape");
  await app.menus.expectClosed("Close more");
  await app.menus.expectItemFocused("Tab src", "Close more");
  await app.press("ArrowUp");
  await app.menus.expectItemFocused("Tab src", "Close tab");
  await app.press("ArrowDown", "Escape");
  await app.menus.expectClosed("Tab src");
});
