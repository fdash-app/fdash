import { expect, test } from "./fixtures/test.ts";
import { writeScreensFile } from "./fixtures/work-root.ts";
import { AccessibilityScan } from "./pages/accessibility-scan.ts";
import { DescribedScreen } from "./pages/described-screen.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { FittedMenu } from "./pages/fitted-menu.ts";

/** Rows, columns, bars and panels of a described screen, arranged for the room the tab has (ADR-0060). */
const WIDE = 2400;
/** Half of it is less than the 24 units that the wide arrangement needs. */
const NARROW = 1000;
/** What may leave the first bar of "Shelf", in its order. */
const TOOLS = ["Lend", "Large", "Sort", "Export", "Usual widths", "Forget all"];

/** The dots of a menu with a name have it, too. */
const DOTS = "Tools for the pages";

test.use({ viewport: { width: WIDE, height: 900 } });

test.beforeEach(() => writeScreensFile());

test("a menu puts what has no room behind its dots, and keeps what must stay", async ({ page }, info) => {
  const app = new FdashApp(page);
  const shelf = new DescribedScreen(page, "Shelf");
  const scan = new AccessibilityScan(page, info);
  await app.open();
  await shelf.openFromList(app);
  await expect(shelf.button("Forget all")).toBeVisible();
  await expect(shelf.button("More")).toBeHidden();
  await scan.expectNoViolations("a screen of areas with room");

  await shelf.inWindow(340);
  await expect(shelf.button("Help")).toBeVisible();
  await expect(shelf.button("Add book")).toBeVisible();
  await expect(shelf.button("Export")).toBeHidden();
  await scan.expectNoViolations("a screen of areas without room");
  await shelf.chooseRare("Export");
  await shelf.expectText("Exported");
  await shelf.expectNoSidewaysScroll();
});

test("a switch works from the menu of a bar as from the bar", async ({ page }) => {
  const app = new FdashApp(page);
  const shelf = new DescribedScreen(page, "Shelf");
  await app.open();
  await shelf.openFromList(app);
  await shelf.button("Large").click();
  await expect(shelf.button("Large")).toHaveAttribute("aria-pressed", "true");
  await shelf.expectText("Large covers");
  await shelf.inWindow(600);
  await expect(shelf.button("Large")).toBeHidden();
  const rest = await shelf.notInBar(TOOLS);
  await shelf.button("More").click();
  await shelf.expectMenu(rest, { Large: true });
  await shelf.chooseSwitch("Large");
  await shelf.inWindow(WIDE);
  await expect(shelf.button("Large")).toHaveAttribute("aria-pressed", "false");
  await shelf.expectText("Small covers");
});

test("a menu full of what should stay takes a second line, and nothing is lost", async ({ page }) => {
  const app = new FdashApp(page);
  const bar = new DescribedScreen(page, "Full bar");
  await app.open();
  await bar.openFromList(app);
  await expect(bar.button(DOTS)).toBeHidden();
  // One panel already: with the other layout the whole screen is drawn anew.
  await bar.inWindow(700);
  await bar.button("Print").focus();
  for (const width of [485, 406, 306]) {
    await bar.inWindow(width);
    for (const name of ["Previous", "Next", "Compare", "Write everything down", DOTS])
      await expect(bar.button(name)).toBeInViewport({ ratio: 1 });
    await bar.expectNoSidewaysScroll();
  }
  await expect(bar.button(DOTS)).toBeFocused();
  const rest = await bar.notInBar(["About the library", "Print"]);
  await page.keyboard.press("Enter");
  await bar.expectMenu(rest);
});

/** The menus of "Workbench" with the title before them. */
const MENUS = [
  ["Header tools", "Albums by their year"],
  ["Bar tools", "Sorted by their name"],
  ["Own tools"],
] as const;

test("a menu takes the room it needs and gives the rest away, wherever it stands", async ({ page }) => {
  const app = new FdashApp(page);
  await app.open();
  await new DescribedScreen(page, "Workbench").openFromList(app);
  for (const [name, title] of MENUS) await new FittedMenu(page, "Workbench", name, title).expectRoomUsed();
});

test("the other arrangement keeps the focus and what is typed", async ({ page }) => {
  const app = new FdashApp(page);
  const shelf = new DescribedScreen(page, "Shelf");
  await app.open();
  await shelf.openFromList(app);
  await shelf.field("Search").fill("e");
  await expect(shelf.row("Books", "Solaris")).toBeHidden();
  await shelf.inWindow(NARROW);
  await expect(shelf.field("Search")).toBeFocused();
  await page.keyboard.type("m");
  await expect(shelf.field("Search")).toHaveValue("em");
  await expect(shelf.row("Books", "Emma")).toBeVisible();
  await expect(shelf.row("Books", "Dune")).toBeHidden();
  await shelf.inWindow(WIDE);
  await expect(shelf.field("Search")).toBeFocused();
  await expect(shelf.field("Search")).toHaveValue("em");
});

test("a panel takes the focus as it opens, and gives it back as it closes", async ({ page }) => {
  const app = new FdashApp(page);
  const shelf = new DescribedScreen(page, "Shelf");
  await app.open();
  await shelf.openFromList(app);
  await shelf.button("Lend").click();
  const panel = shelf.panel("Lend a book");
  await expect(shelf.field("To whom")).toBeFocused();
  await page.keyboard.type("Ada");
  await page.keyboard.press("Escape");
  await expect(panel).toBeHidden();
  await expect(shelf.button("Lend")).toBeFocused();
  // Its handler waits for the focus it asked for, and the button takes no press until it ended.
  await expect(shelf.button("Lend")).not.toHaveAttribute("aria-busy");
  await page.keyboard.press("Enter");
  await expect(shelf.field("To whom")).toHaveValue("Ada");
  await shelf.button("Close “Lend a book”").click();
  await expect(panel).toBeHidden();
});

/** The borders of "Shelf": the plugin keeps the first one, fdash those above the text at the end and before the details. */
const SHELVES = "Width of the shelves";
const TEXT = "Height of the books";
const DETAILS = "Width of the book";

test("a row that stands otherwise keeps the focus in its details", async ({ page }) => {
  const app = new FdashApp(page);
  const shelf = new DescribedScreen(page, "Shelf");
  await app.open();
  await shelf.openFromList(app);
  await shelf.table("Books").press("Enter");
  const note = shelf.field("Note");
  await note.fill("Again");
  await shelf.inWindow(NARROW);
  await expect(note).toBeFocused();
  await page.keyboard.type("!");
  await expect(note).toHaveValue("Again!");
  await shelf.inWindow(WIDE);
  await expect(note).toBeFocused();
});

test("a border moves across and down, stays behind another tab and in another width, goes back, and is not stored", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const shelf = new DescribedScreen(page, "Shelf");
  await app.open();
  await shelf.openFromList(app);
  await shelf.cell("Books", "Emma").click();
  const [across, down] = [await shelf.shareAt(DETAILS), await shelf.shareAt(TEXT)];
  await shelf.dragSplitter(DETAILS, { dx: -120 });
  await shelf.dragSplitter(TEXT, { dy: -150 });
  const moved = [await shelf.shareAt(DETAILS), await shelf.shareAt(TEXT)] as const;
  expect(moved[0]).toBeLessThan(across);
  expect(moved[1]).toBeLessThan(down);
  await shelf.inWindow(NARROW);
  await expect(shelf.splitter(DETAILS)).toBeHidden();
  await shelf.inWindow(WIDE);
  await shelf.expectShare(DETAILS, moved[0]);
  await app.right.tab("Locations").click();
  await expect(shelf.splitter(DETAILS)).toBeHidden();
  await app.right.tab("Shelf").click();
  await shelf.expectShare(DETAILS, moved[0]);
  await shelf.expectShare(TEXT, moved[1]);
  await shelf.splitter(DETAILS).dblclick();
  await shelf.expectShare(DETAILS, across);
  await page.reload();
  await shelf.cell("Books", "Emma").click();
  await shelf.expectShare(TEXT, down);
});

test("a plugin that keeps the sizes hears of them, and puts them back", async ({ page }) => {
  const app = new FdashApp(page);
  const shelf = new DescribedScreen(page, "Shelf");
  await app.open();
  await shelf.openFromList(app);
  const before = await shelf.shareAt(SHELVES);
  await shelf.dragSplitter(SHELVES, { dx: 100 });
  const moved = await shelf.shareAt(SHELVES);
  expect(moved).toBeGreaterThan(before);
  // The plugin draws anew, and what it says is where the user left it.
  await shelf.button("Sort").click();
  await shelf.expectText("Sorted");
  await shelf.expectShare(SHELVES, moved);
  await shelf.button("Usual widths").click();
  await shelf.expectShare(SHELVES, before);
  await shelf.dragSplitter(SHELVES, { dx: 100 });
  await shelf.expectShare(SHELVES, moved);
  await shelf.splitter(SHELVES).dblclick();
  await shelf.expectShare(SHELVES, before);
});
