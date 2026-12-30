import { writeEdited } from "./fixtures/edited-files.ts";
import { test } from "./fixtures/test.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { TextEditorPage } from "./pages/text-editor.ts";

/** What only a phone has to show of the text editor. */
const FILE = "phone-notes.txt";

test("both rows of the search fit above the keyboard of a phone, with room for a finger", async ({
  page,
}) => {
  writeEdited(FILE, "one\ntwo\n");
  const app = new FdashApp(page);
  await app.openSingle("/");
  await app.single.goTo("/work/lines");
  await app.single.tapRow(FILE);
  await app.single.longPressTab(FILE);
  await app.menus.choose(`Tab ${FILE}`, "Open with…");
  await app.viewers.choose(FILE, "Text editor");
  const text = new TextEditorPage(page, FILE);
  await text.expectEditable("one\ntwo\n");
  await text.openReplace("switch");
  const size = page.viewportSize() ?? { width: 0, height: 0 };
  // As the keyboard does.
  await page.setViewportSize({ width: size.width, height: Math.round(size.height * 0.55) });
  await text.expectReplaceFits();
});
