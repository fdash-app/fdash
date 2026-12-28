import { rememberedOn } from "./fixtures/remembered-screens.ts";
import { expect, test } from "./fixtures/test.ts";
import { writeScreensFile } from "./fixtures/work-root.ts";
import { AccessibilityScan } from "./pages/accessibility-scan.ts";
import { DescribedScreen } from "./pages/described-screen.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { FittedMenu } from "./pages/fitted-menu.ts";

/** The dots of the menu in "Full bar", which has a name. */
const DOTS = "Tools for the pages";

/** The arrangement of a described screen for little room, on a phone (ADR-0060). */
test("a phone gets the arrangement for little room, with the rest of a bar in its menu", async ({
  page,
}, info) => {
  writeScreensFile();
  const app = new FdashApp(page);
  const shelf = new DescribedScreen(page, "Shelf");
  const scan = new AccessibilityScan(page, info);
  await app.openSingle();
  await shelf.openOnPhone(app);
  await expect(shelf.button("Add book")).toBeVisible();
  await expect(shelf.field("Search")).toBeVisible();
  await expect(shelf.button("Forget all")).toBeHidden();
  await shelf.expectNoSidewaysScroll();
  await scan.expectNoViolations("a screen of areas on a phone");
  const tools = ["Lend", "Large", "Sort", "Export", "Usual widths", "Forget all"];
  const rest = await shelf.notInBar(tools);
  await shelf.button("More").tap();
  await scan.expectNoViolations("the menu of a bar on a phone");
  await shelf.expectMenu(rest);
});

test("a menu full of what should stay keeps all of it within reach on a phone", async ({ page }, info) => {
  writeScreensFile();
  const app = new FdashApp(page);
  const bar = new DescribedScreen(page, "Full bar");
  const scan = new AccessibilityScan(page, info);
  await app.openSingle();
  await bar.openOnPhone(app);
  for (const name of ["Previous", "Next", "Compare", "Write everything down", DOTS])
    await expect(bar.button(name)).toBeInViewport({ ratio: 1 });
  await bar.expectNoSidewaysScroll();
  await scan.expectNoViolations("a full bar on a phone");
  const rest = await bar.notInBar(["About the library", "Print"]);
  await bar.button(DOTS).tap();
  await bar.expectMenu(rest);
});

test("a menu takes the room it needs and gives the rest away, with a finger too", async ({ page }) => {
  writeScreensFile();
  const app = new FdashApp(page);
  await app.openSingle();
  await new DescribedScreen(page, "Workbench").openOnPhone(app);
  for (const [name, title] of [
    ["Header tools", "Albums by their year"],
    ["Bar tools", "Sorted by their name"],
    ["Own tools"],
  ] as const)
    await new FittedMenu(page, "Workbench", name, title).expectRoomUsed();
});

test("the details lie over the whole screen on a phone, and Back gives it again", async ({ page }, info) => {
  writeScreensFile();
  const app = new FdashApp(page);
  const shelf = new DescribedScreen(page, "Shelf");
  const scan = new AccessibilityScan(page, info);
  await app.openSingle();
  await shelf.openOnPhone(app);
  await shelf.tapRow("Books", "Emma");
  await expect(shelf.details("Emma")).toBeVisible();
  await scan.expectNoViolations("the details over a screen of areas");
  await shelf.typeInDetails("Emma", "Note", "Again");
  await shelf.goBackFrom("Emma");
  await expect(shelf.details("Emma")).toBeHidden();
  await shelf.tapRow("Books", "Emma");
  await shelf.expectInDetails("Emma", "Note", "Again");
  await app.history.back();
  await expect(shelf.details("Emma")).toBeHidden();
  await expect(shelf.root).toBeVisible();
});

test("a phone remembers a screen apart from the computer, and resets it from the tab's menu", async ({
  page,
  request,
}) => {
  writeScreensFile();
  const app = new FdashApp(page);
  const shelf = new DescribedScreen(page, "Shelf");
  // The shelves are hidden for want of room, so only the switch says it.
  const large = shelf.button("Large");
  await app.openSingle();
  await shelf.openOnPhone(app);
  await large.tap();
  await expect(large).toHaveAttribute("aria-pressed", "true");
  // Not left to the page that goes away: Chromium ends the emulation of a phone first, and it would speak as a computer.
  await expect.poll(() => rememberedOn(request, "sample-screens")).toEqual(["phone"]);
  await page.reload();
  await expect(large).toHaveAttribute("aria-pressed", "true");
  await app.single.longPressTab("Shelf");
  await app.menus.choose("Tab Shelf", "Reset the view");
  await expect(large).toHaveAttribute("aria-pressed", "false");
  await expect.poll(() => rememberedOn(request, "sample-screens")).toEqual([]);
});
