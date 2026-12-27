import { expect, test } from "./fixtures/test.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { waitFrames } from "./pages/frames.ts";

/** The lines of the dual layout under a finger: their controls are hit over their own line and no other (brief 11.7 item 11). */
test.use({ viewport: { width: 1280, height: 800 } });

test("on a tablet a crumb and a column title are hit over their whole line", async ({ page }) => {
  const app = new FdashApp(page);
  await app.open();
  await app.left.goTo("/work/src");
  await app.left.expectFolder("src");
  const { checks } = app.single;
  await checks.expectTouchTargets(app.left.crumb("work"), "pathRow");
  await checks.expectTouchTargets(app.left.columnTitle("Name"), "pathRow");
});

test("on a tablet the function keys do not scroll up and down", async ({ page }) => {
  const app = new FdashApp(page);
  await app.open();
  await app.left.goTo("/work/src");
  await app.left.expectFolder("src");
  const key = app.functionKey("New folder");
  const before = await key.boundingBox();
  await key.hover();
  await page.mouse.wheel(0, 50);
  await waitFrames(page, 3);
  expect(await key.boundingBox()).toEqual(before);
});
