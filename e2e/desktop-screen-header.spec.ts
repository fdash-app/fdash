import { expect, test } from "./fixtures/test.ts";
import { writeScreensFile } from "./fixtures/work-root.ts";
import { DescribedScreen } from "./pages/described-screen.ts";
import { DetachedWindow } from "./pages/detached-window.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { ScreenHeader } from "./pages/screen-header.ts";

/** The header of a tab is what the plugin writes, and nothing where it writes none (ADR-0060). */
test.beforeEach(() => writeScreensFile());

test("a header may have fields in the place of a name, and says below it what is wrong", async ({ page }) => {
  const app = new FdashApp(page);
  const lookup = new DescribedScreen(page, "Lookup");
  const header = new ScreenHeader(page, "Lookup");
  await app.open();
  await lookup.openFromList(app);
  await expect(header.title()).toBeHidden();
  for (const control of [header.field("From year"), header.select("Shelf"), header.button("All again")])
    await header.expectWithin(control);

  await header.field("From year").fill("1900");
  await lookup.expectRows("Books", /\d{4}/, 2);
  await header.select("Shelf").selectOption("Novels");
  await lookup.expectRows("Books", /\d{4}/, 0);
  await header.field("From year").fill("19x");
  await lookup.expectText("Type a year");
  await header.button("All again").click();
  await expect(header.field("From year")).toHaveValue("");
});

test("a screen without a header has its room, and Tab goes between it and the other panel", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const bare = new DescribedScreen(page, "Bare");
  const header = new ScreenHeader(page, "Bare");
  await app.open();
  await bare.openFromList(app);
  await header.expectNone();

  await bare.button("Header").click();
  await expect(header.title()).toBeVisible();
  expect(await header.height()).toBeGreaterThan(0);
  await bare.button("Header").click();
  await header.expectNone();

  await app.left.list.focus();
  await app.press("Tab");
  await expect(bare.table("Books")).toBeFocused();
  await app.press("Shift+Tab");
  await expect(bare.button("Header")).toBeFocused();
  await app.press("Shift+Tab");
  await expect(bare.field("Year")).toBeFocused();
});

test("a window of its own keeps the name and the way back, whatever the plugin writes", async ({ page }) => {
  const app = new FdashApp(page);
  const bare = new DescribedScreen(page, "Bare");
  await app.open();
  await bare.openFromList(app);
  const window = await DetachedWindow.open(app, page, "Bare");
  const header = new ScreenHeader(window.page, "Bare");
  await expect(header.title()).toBeVisible();
  const width = window.page.viewportSize()?.width ?? 0;
  await header.expectAttachAtEnd(width);
  await header.expectDrags(header.title(), true);
  await window.attachBack("Bare");
  await window.expectClosed();
  await new ScreenHeader(page, "Bare").expectNone();
});

test("fields in the strip of a window are used, not dragged", async ({ page }) => {
  const app = new FdashApp(page);
  const lookup = new DescribedScreen(page, "Lookup");
  await app.open();
  await lookup.openFromList(app);
  const window = await DetachedWindow.open(app, page, "Lookup");
  const header = new ScreenHeader(window.page, "Lookup");
  await expect(header.field("From year")).toBeVisible();
  await expect(header.title()).toBeHidden();
  for (const control of [header.field("From year"), header.select("Shelf"), header.button("All again")])
    await header.expectDrags(control, false);
  await header.expectAttachAtEnd(window.page.viewportSize()?.width ?? 0);
  await header.field("From year").click();
  await expect(header.field("From year")).toBeFocused();
});
