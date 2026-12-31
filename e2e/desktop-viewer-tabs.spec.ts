import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { Page } from "@playwright/test";
import { writeManyImages, writeMediaFiles } from "./fixtures/media-files.ts";
import { COMPUTER } from "./fixtures/run-folders.ts";
import { expect, test } from "./fixtures/test.ts";
import { WORK_ROOT, writeText, writeViewerFiles } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { ImageViewerPage } from "./pages/image-viewer.ts";
import { LargeText } from "./pages/large-text.ts";
import { ViewerFileDrag } from "./pages/viewer-file-drag.ts";
import { ViewerPlace } from "./pages/viewer-place.ts";

/**
 * Viewers as tabs of the dual layout (ADR-0038): a viewer opens in the panel opposite the list it came from,
 * Escape and Back close it, F3 goes back and leaves it open. Its page is loaded once, whatever is shown
 * meanwhile. Tab and Shift+Tab switch panels in a viewer as in a list.
 */
const HELLO = "hello.txt";
const LOG = "app.log";
const TEXT_VIEWER = "Text viewer";
const LOG_VIEWER = "Log viewer";
/** A file whose viewer is a page in a frame, which a move in the document would load again. */
const RED = "a-red.png";
const IMAGE_VIEWER = "Image viewer";

async function openTexts(app: FdashApp): Promise<void> {
  writeViewerFiles();
  await app.open();
  await app.left.goTo("/work/texts");
  await app.left.expectFolder("texts");
}

/** The pictures, with a log beside them. */
async function openMedia(app: FdashApp): Promise<void> {
  writeMediaFiles();
  writeFileSync(join(WORK_ROOT, "media", LOG), "2026-12-21 started\n");
  await app.open();
  await app.left.goTo("/work/media");
  await app.left.expectFolder("media");
}

async function view(app: FdashApp, file: string, viewer: string): Promise<void> {
  await app.left.expectFocused();
  await app.left.cursorTo(file);
  await app.left.list.press("F3");
  await app.viewers.expectOpen(file, viewer);
  await app.viewers.expectPageFocused(file, viewer);
}

/** The viewer is the last tab of the other panel; the list it came from is alone in its own. */
async function expectBeside(app: FdashApp, file: string, folder = "texts"): Promise<void> {
  await app.tabMoves.expectNames(app.left.tabs, [folder]);
  await app.tabMoves.expectNames(app.right.tabs, ["Locations", file]);
}

test("F3 goes back to the list and leaves the viewer open; F3 on the file shows the same page", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await openMedia(app);
  await view(app, RED, IMAGE_VIEWER);
  await expectBeside(app, RED, "media");
  await new ImageViewerPage(page).expectImage(RED, 320, 200);
  await app.viewers.markPage();

  await app.viewers.pressInPage(RED, IMAGE_VIEWER, "F3");
  await expect(app.left.list).toBeFocused();
  await app.left.expectCursor(RED);
  await app.viewers.expectOpen(RED, IMAGE_VIEWER);

  await view(app, RED, IMAGE_VIEWER);
  await expectBeside(app, RED, "media");
  await app.viewers.expectSamePage();
});

test("the panel a viewer covered shows its tab again after Escape and after Back", async ({ page }) => {
  const app = new FdashApp(page);
  await openTexts(app);
  await app.right.goTo("/work/src");
  await app.right.expectFolder("src");
  await app.tabMoves.newTabButton(app.right.tabStrip).click();
  await app.right.goTo("/work/dst");
  await app.right.expectFolder("dst");
  await app.right.tab("src").click();
  await app.right.expectFolder("src");
  await app.left.click(HELLO);
  const leave = [() => app.viewers.pressInPage(HELLO, TEXT_VIEWER, "Escape"), () => app.history.back()];
  for (const close of leave) {
    await view(app, HELLO, TEXT_VIEWER);
    await app.tabMoves.expectNames(app.right.tabs, ["src", "dst", HELLO]);
    await app.left.expectFolder("texts");
    await close();
    await app.viewers.expectClosed(HELLO);
    await app.right.expectFolder("src");
    await app.left.expectFocused();
    await app.left.expectCursor(HELLO);
  }
});

test("F5 asks for the target while the other panel shows a viewer", async ({ page }) => {
  const app = new FdashApp(page);
  await openTexts(app);
  await view(app, HELLO, TEXT_VIEWER);
  await app.viewers.pressInPage(HELLO, TEXT_VIEWER, "F3");
  await app.left.expectFocused();
  await app.left.list.press("F5");
  await app.picker.expectOpen("Copy to folder");
});

test("a viewer and the tab it covers outlast a visit to the single layout", async ({ page }) => {
  const app = new FdashApp(page);
  await openTexts(app);
  await view(app, HELLO, TEXT_VIEWER);
  await page.setViewportSize({ width: 420, height: 800 });
  await app.viewers.expectPageFills();
  await page.setViewportSize({ width: 1280, height: 720 });
  await expectBeside(app, HELLO);
  await app.left.expectFolder("texts");
  await app.viewers.close(HELLO);
  await app.tabMoves.expectNames(app.right.tabs, ["Locations"]);
  await app.left.expectFocused();
});

test("the list is where it was scrolled to after a viewer and after another tab", async ({ page }) => {
  mkdirSync(join(WORK_ROOT, "long"));
  for (let index = 100; index < 400; index += 1) writeFileSync(join(WORK_ROOT, "long", `${index}.txt`), "");
  const app = new FdashApp(page);
  await app.open();
  await app.left.goTo("/work/long");
  await expect(app.left.status).toContainText("300");
  await app.mouse.wheelOver(app.left.row("103.txt"), 3000);
  await expect(app.left.row("103.txt")).toBeHidden();
  const names = await app.left.rowNames();
  const middle = names[Math.floor(names.length / 2)] ?? "";
  const before = await app.left.rowBox(middle);
  await app.left.openWithDoubleClick(middle);
  await app.viewers.expectOpen(middle, TEXT_VIEWER);
  await app.viewers.pressInHeader(middle, "Escape");
  await app.viewers.expectClosed(middle);
  await app.left.expectCursor(middle);
  expect(await app.left.rowBox(middle)).toEqual(before);

  await app.tabMoves.newTabButton(app.left.tabStrip).click();
  await app.left.goTo("/work");
  await app.left.expectFolder("work");
  await app.left.tab("long").click();
  await app.left.expectCursor(middle);
  expect(await app.left.rowBox(middle)).toEqual(before);
});

test("a file dropped from the computer on the text viewer opens nothing", async ({ page }) => {
  const app = new FdashApp(page);
  await openTexts(app);
  await view(app, HELLO, TEXT_VIEWER);
  await expect(app.viewers.textOf(HELLO)).toContainText("Hello from fdash");
  await expectDropOpensNothing(app, page, HELLO, TEXT_VIEWER, new ViewerFileDrag(page));
  await expect(app.viewers.textOf(HELLO)).toContainText("Hello from fdash");
});

test("a file dropped from the computer on a viewer's page opens nothing", async ({ page }) => {
  const app = new FdashApp(page);
  await openMedia(app);
  await view(app, RED, IMAGE_VIEWER);
  const image = new ImageViewerPage(page);
  await image.expectImage(RED, 320, 200);
  await app.viewers.markPage();
  await expectDropOpensNothing(app, page, RED, IMAGE_VIEWER, new ViewerFileDrag(page, image.stage));
  await app.viewers.expectSamePage();
});

async function expectDropOpensNothing(
  app: FdashApp,
  page: Page,
  file: string,
  viewer: string,
  files: ViewerFileDrag,
): Promise<void> {
  await files.watch();
  const address = page.url();
  mkdirSync(COMPUTER, { recursive: true });
  writeFileSync(join(COMPUTER, "dropped.txt"), "from the computer");
  await app.left.dropFromDisk(app.viewers.frameElement(file, viewer), [join(COMPUTER, "dropped.txt")]);
  await files.expectRefused();
  await app.viewers.expectOpen(file, viewer);
  expect(page.url()).toBe(address);
  expect(page.context().pages()).toHaveLength(1);
}

test("two viewers stay loaded while their tabs take turns", async ({ page }) => {
  const app = new FdashApp(page);
  await openMedia(app);
  await view(app, RED, IMAGE_VIEWER);
  await new ImageViewerPage(page).expectImage(RED, 320, 200);
  await app.viewers.markPage();
  await app.viewers.pressInPage(RED, IMAGE_VIEWER, "F3");
  await view(app, LOG, LOG_VIEWER);
  await app.viewers.expectLogPage(LOG, "Log: app.log", "2026-12-21 started");

  await app.right.tab(RED).click();
  await app.viewers.expectOpen(RED, IMAGE_VIEWER);
  await app.viewers.expectBehind(LOG, LOG_VIEWER);
  await app.viewers.expectSamePage();
});

test("a viewer moved to the other panel keeps its page", async ({ page }) => {
  const app = new FdashApp(page);
  await openMedia(app);
  await view(app, RED, IMAGE_VIEWER);
  await new ImageViewerPage(page).expectImage(RED, 320, 200);
  await app.viewers.markPage();
  await app.tabMoves.drag(app.right.tab(RED), app.left.tab("media"), { side: "start" });
  await app.tabMoves.expectNames(app.left.tabs, [RED, "media"]);
  await app.tabMoves.expectNames(app.right.tabs, ["Locations"]);
  await app.viewers.expectOpen(RED, IMAGE_VIEWER);
  await app.viewers.expectSamePage();
});

test("a reload shows the viewer again with the focus in its page, and Back closes it once", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await openTexts(app);
  await view(app, HELLO, TEXT_VIEWER);
  await app.history.reload();
  await app.viewers.expectOpen(HELLO, TEXT_VIEWER);
  await app.viewers.expectPageFocused(HELLO, TEXT_VIEWER);
  // The browser still holds the viewer's entry: it is taken over, not set a second time.
  await app.history.back();
  await app.viewers.expectClosed(HELLO);
  await app.left.expectFolder("texts");
  await app.left.expectCursor(HELLO);
});

/** The end of `large.txt`. */
const FAR = /"byte":5\d{5}\b/;

test("a key pressed in the text before it is where it was keeps the reader where they are", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const place = new ViewerPlace(page);
  await openTexts(app);
  await view(app, "large.txt", TEXT_VIEWER);
  await app.viewers.scrollUntilShown("large.txt", "Line 20000 of the large file");
  await place.whenKept(FAR);
  const reads = await app.traffic.holdContentReads();
  await app.history.reload();
  await reads.expectHeld();
  await app.viewers.pressInPage("large.txt", TEXT_VIEWER, "Home");
  await reads.release();
  await app.viewers.expectSaid("large.txt", "566 KiB · UTF-8");
  await place.expectAt(0);
});

test("the text viewer is where it was after a reload, and after many others were opened", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const place = new ViewerPlace(page);
  await openTexts(app);
  const others = ["1.txt", "2.txt", "3.txt", "4.txt", "5.txt"];
  for (const name of others) writeFileSync(join(WORK_ROOT, "texts", name), name);
  await view(app, "large.txt", TEXT_VIEWER);
  await app.viewers.scrollUntilShown("large.txt", "Line 20000 of the large file");
  const left = await place.textWhenKept(FAR);
  await app.history.reload();
  await app.viewers.expectOpen("large.txt", TEXT_VIEWER);
  await place.expectAt(left);

  // More pages than stay loaded behind the one on screen: the first is dropped.
  let shown = "large.txt";
  for (const file of others) {
    await app.viewers.pressInPage(shown, TEXT_VIEWER, "F3");
    await app.left.expectFocused();
    await view(app, file, TEXT_VIEWER);
    shown = file;
  }
  await app.right.tab("large.txt").click();
  await app.viewers.expectOpen("large.txt", TEXT_VIEWER);
  await place.expectAt(left);
});

test("a viewer shows its file again after its page was dropped", async ({ page }) => {
  const app = new FdashApp(page);
  const image = new ImageViewerPage(page);
  writeManyImages();
  await app.open();
  await app.left.goTo("/work/many");
  await app.left.expectFolder("many");
  const [first = "", ...others] = ["100.png", "101.png", "102.png", "103.png", "104.png", "105.png"];
  await view(app, first, IMAGE_VIEWER);
  await image.expectImage(first, 40, 30);
  await app.viewers.markPage();
  let shown = first;
  for (const file of others) {
    await app.viewers.pressInPage(shown, IMAGE_VIEWER, "F3");
    await app.left.expectFocused();
    await view(app, file, IMAGE_VIEWER);
    shown = file;
  }
  await app.right.tab(first).click();
  await app.viewers.expectOpen(first, IMAGE_VIEWER);
  await image.expectImage(first, 40, 30);
  await app.viewers.expectOtherPage();
});

test("the place is kept in a text with Windows line ends and empty lines", async ({ page }) => {
  const app = new FdashApp(page);
  const place = new ViewerPlace(page);
  await openTexts(app);
  await view(app, "spaced.txt", TEXT_VIEWER);
  // The line at the top is another one of three each time, the empty ones among them.
  for (const pixels of [2000, 2020, 2040, 2060]) {
    const left = await place.whenKeptAfter(() => place.scrollTo(pixels));
    await app.history.reload();
    await app.viewers.expectOpen("spaced.txt", TEXT_VIEWER);
    await place.expectAt(left);
  }
});

test("a file that one viewer opens can be opened otherwise from its tab, which is no folder", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await openMedia(app);
  await view(app, RED, IMAGE_VIEWER);
  await app.right.openTabMenu(RED);
  await app.menus.expectNoItem(`Tab ${RED}`, "Set as home");
  await app.menus.choose(`Tab ${RED}`, "Open with…");
  await app.viewers.expectChoices(RED, [IMAGE_VIEWER, "Download"]);
});

test("Back leaves a locked viewer open", async ({ page }) => {
  const app = new FdashApp(page);
  await openTexts(app);
  await view(app, HELLO, TEXT_VIEWER);
  await app.right.openTabMenu(HELLO);
  await app.menus.choose(`Tab ${HELLO}`, "Lock tab");
  await app.history.back();
  await app.left.expectFocused();
  await app.viewers.expectOpen(HELLO, TEXT_VIEWER);
  await app.left.expectFolder("texts");
});

test("the keys of file operations do nothing while a viewer is the active tab", async ({ page }) => {
  const app = new FdashApp(page);
  await openTexts(app);
  await view(app, HELLO, TEXT_VIEWER);
  for (const key of ["F5", "F6", "F8", "Delete"]) await app.viewers.pressInHeader(HELLO, key);
  await app.viewers.expectNothingAsked();
  await app.viewers.expectOpen(HELLO, TEXT_VIEWER);
});

for (const key of ["Tab", "Shift+Tab"]) {
  // Owner decision 2026-12-25: before, Tab went to the controls of the viewer.
  test(`${key} goes from a viewer to the list and back, from its page and from its header`, async ({
    page,
  }) => {
    const app = new FdashApp(page);
    await openTexts(app);
    await view(app, HELLO, TEXT_VIEWER);
    await app.viewers.pressInPage(HELLO, TEXT_VIEWER, key);
    await app.left.expectFocused();
    await app.left.expectCursor(HELLO);
    await app.left.cursorTo(LOG);
    await app.press(key);
    await app.viewers.expectPageFocused(HELLO, TEXT_VIEWER);
    await app.viewers.pressInHeader(HELLO, key);
    await app.left.expectFocused();
    await app.left.expectCursor(LOG);
    // The page is there to be used: its own keys and the viewer's work at once.
    await app.press(key);
    await app.viewers.pressInPage(HELLO, TEXT_VIEWER, "Escape");
    await app.viewers.expectClosed(HELLO);
  });
}

test("Alt+F10 goes to the buttons of a viewer's panel, which the arrows walk", async ({ page }) => {
  const app = new FdashApp(page);
  await openTexts(app);
  await view(app, HELLO, TEXT_VIEWER);
  await app.viewers.pressInPage(HELLO, TEXT_VIEWER, "Alt+F10");
  await app.right.expectTabFocused("Locations");
  await app.press("ArrowLeft");
  await app.viewers.expectHeaderEndFocused(HELLO);
  await app.press("Escape");
  await app.viewers.expectPageFocused(HELLO, TEXT_VIEWER);
  await app.viewers.pressInPage(HELLO, TEXT_VIEWER, "Alt+F10");
  await app.right.expectTabFocused("Locations");
  await app.press("Tab");
  await app.left.expectFocused();
});

test("the walk through the buttons goes on after a dialog or a menu that one of them opened", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await openTexts(app);
  await view(app, LOG, LOG_VIEWER);
  // This test viewer hands no keys back, so from its header.
  await app.viewers.pressInHeader(LOG, "Alt+F10");
  await app.right.expectTabFocused("Locations");
  await app.press("ArrowRight");
  await app.right.expectTabFocused(LOG);
  await app.press("Shift+F10");
  await app.menus.choose(`Tab ${LOG}`, "Open with…");
  await expect(app.viewers.openWith(LOG)).toBeVisible();
  await app.press("Escape");
  await expect(app.viewers.openWith(LOG)).toBeHidden();
  await app.right.expectTabFocused(LOG);
  await app.press("Shift+F10");
  await app.menus.expectOpen(`Tab ${LOG}`);
  await app.press("Escape");
  await app.menus.expectClosed(`Tab ${LOG}`);
  await app.right.expectTabFocused(LOG);
  await app.press("Escape");
  await app.viewers.expectPageFocused(LOG, LOG_VIEWER);
});

test("with one panel Tab goes from the header into the page and out of it to the header again", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await openTexts(app);
  await view(app, HELLO, TEXT_VIEWER);
  await page.setViewportSize({ width: 420, height: 800 });
  await app.viewers.expectPageFills();
  await app.viewers.pressInHeader(HELLO, "Tab");
  await app.viewers.expectPageFocused(HELLO, TEXT_VIEWER);
  await app.viewers.leavePageWithTab(HELLO);
});

// The viewer is shown when the probe of the file's content answered; meanwhile the user goes on.
test("a dialog opened while the file is probed stays in front of the viewer and keeps the focus", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await openTexts(app);
  const probe = await app.traffic.holdRequests("/fs/hints");
  await app.left.cursorTo(LOG);
  await app.left.list.press("F3");
  await probe.expectHeld();
  await app.left.list.press("F7");
  await app.fileDialog.expectOpen("New folder");
  await probe.release();
  await app.viewers.expectPage(LOG, LOG_VIEWER);
  await app.fileDialog.fillName("New folder", "in front");
  await app.fileDialog.expectFieldAndButtonsInView("New folder");
  await app.fileDialog.cancel("New folder");
  await app.viewers.expectOpen(LOG, LOG_VIEWER);
});

test("a text that is shown goes on, however many others are read in the other panel", async ({ page }) => {
  const others = ["one.txt", "two.txt", "three.txt", "four.txt"];
  const app = new FdashApp(page);
  writeViewerFiles();
  for (const name of others) writeText(name, `The text of ${name}\n`);
  await app.open();
  await app.left.goTo("/work/texts");
  await app.left.expectFolder("texts");
  for (const name of others) {
    await view(app, name, TEXT_VIEWER);
    await app.viewers.pressInPage(name, TEXT_VIEWER, "F3");
  }
  // From the list on the right it opens on the left, where it stays in view.
  await app.right.tab("Locations").click();
  await app.right.goTo("/work/texts");
  await app.right.cursorTo(HELLO);
  await app.right.list.press("F3");
  await app.viewers.expectPageFocused(HELLO, TEXT_VIEWER);
  // Each of them is used again after it.
  for (const name of others) {
    await app.right.tab(name).click();
    await expect(app.viewers.textOf(name)).toHaveText(`The text of ${name}\n`);
  }

  await app.viewers.textOf(HELLO).click();
  await app.viewers.pressInPage(HELLO, TEXT_VIEWER, "Control+f");
  const { field, outcome } = new LargeText(page, HELLO).panel("Find");
  await expect(field).toBeFocused();
  await field.fill("fdash");
  await expect(outcome).toHaveText("1 of 1");
});
