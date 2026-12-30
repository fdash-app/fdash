import { expectKept, expectNothingKept, writeEdited } from "./fixtures/edited-files.ts";
import { expect, test } from "./fixtures/test.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { TextEditorPage } from "./pages/text-editor.ts";
import { UnsavedChangesList } from "./pages/unsaved-changes-list.ts";

/** The list of the files with unsaved changes on a phone. */
const FILE = "list.txt";

test("a finger opens a file from the list and discards its changes", async ({ page, request }) => {
  writeEdited(FILE, "one\n");
  const app = new FdashApp(page);
  await app.openSingle();
  await app.single.goTo("/work/lines");
  await app.single.tapRow(FILE);
  await app.single.longPressTab(FILE);
  await app.menus.choose(`Tab ${FILE}`, "Open with…");
  await app.viewers.choose(FILE, "Text editor");
  const text = new TextEditorPage(page, FILE);
  await text.expectEditable("one\n");
  await text.type("X", 0);
  await expectKept(request, "Xone\n");
  await app.single.closeTabButton(FILE).tap();
  await text.answerClosing("Keep for later");

  const list = new UnsavedChangesList(page);
  await app.header.choose("Unsaved changes");
  await list.open(FILE);
  await text.expectText("Xone\n");
  await app.header.choose("Unsaved changes");
  await list.discard(FILE, "Discard changes");
  await expect(list.file(FILE)).toBeHidden();
  await expectNothingKept(request);
});
