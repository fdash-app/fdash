import { expect, test } from "./fixtures/test.ts";
import { writeManyFiles } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { ListScrollbar } from "./pages/list-scrollbar.ts";
import { setThumbnails } from "./pages/thumbnails-rows.ts";

/** The setting of the feature module `thumbnails` changes what the rows draw, not where the list is. Both layouts. */
test("a list whose cursor is out of view keeps its place when the thumbnails are turned off", async ({
  page,
}) => {
  writeManyFiles("many", 3000);
  const app = new FdashApp(page);
  await app.open();
  await app.any.goTo("/work/many", "many");
  const scrollbar = new ListScrollbar(await app.any.list());
  // With the parent row.
  await scrollbar.expectReal(3001);
  await scrollbar.dragTo(0.5);
  await scrollbar.expectReal(3001);
  const row = await scrollbar.topRow();
  expect(row).toBeGreaterThan(1000);

  await app.openSettings();
  await setThumbnails(app.settings, false);
  await app.settings.save();
  await scrollbar.expectReal(3001);
  expect(await scrollbar.topRow()).toBe(row);
});
