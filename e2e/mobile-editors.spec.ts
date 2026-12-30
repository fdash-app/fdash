import { writeLinesFiles } from "./fixtures/facts-files.ts";
import { expect, test } from "./fixtures/test.ts";
import { enableEditor } from "./fixtures/work-root.ts";
import { LinesInTab } from "./pages/editor-of-lines.ts";
import { FdashApp } from "./pages/fdash-app.ts";

/** On a phone there are no function keys: the editor takes the viewer's place from the menu of the tab. */
const FILE = "a.lines";

test("viewer to editor and back from the menu of the tab, at the same line", async ({ page, request }) => {
  await enableEditor(request);
  writeLinesFiles(3000, 500_001);
  const app = new FdashApp(page);
  await app.openSingle();
  await app.single.goTo("/work/lines");
  await app.single.tapRow(FILE);
  const file = new LinesInTab(page, FILE);
  await file.expectViewed(1);
  await file.viewed.text.press("PageDown");
  await expect.poll(() => file.viewed.firstLine()).toBeGreaterThan(1);
  const seen = await file.viewed.restingLine();

  await app.single.longPressTab(FILE);
  await app.menus.choose(`Tab ${FILE}`, "Open with…");
  await app.viewers.expectGroup(FILE, "Editors", ["Line editor"]);
  await app.viewers.choose(FILE, "Line editor");
  await file.expectEdited(seen);

  await app.single.longPressTab(FILE);
  await app.menus.choose(`Tab ${FILE}`, "Open with…");
  await app.viewers.choose(FILE, "Lines");
  await file.expectViewed(seen);
});
