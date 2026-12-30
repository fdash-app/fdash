import { expectKept, expectNothingKept, readEdited, writeEdited } from "./fixtures/edited-files.ts";
import { expect, test } from "./fixtures/test.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { TextEditorPage } from "./pages/text-editor.ts";
import { UnsavedChangesList } from "./pages/unsaved-changes-list.ts";

/** fdash's list of the files with unsaved changes, offered in the app menu while there are some (ADR-0061). */
const FILE = "list.txt";
const COMMAND = "Unsaved changes";

test("lists a file with changes, opens it in its editor and discards only when asked", async ({
  page,
  request,
}) => {
  writeEdited(FILE, "one\n");
  const app = new FdashApp(page);
  await app.open();
  const list = new UnsavedChangesList(page);
  const appMenu = list.command(app);
  await app.header.openMenu();
  await expect(appMenu).toBeHidden();
  await app.header.closeMenu();

  await app.left.goTo("/work/lines");
  await app.left.expectFocused();
  await app.left.cursorTo(FILE);
  await app.left.list.press("F4");
  const text = new TextEditorPage(page, FILE);
  await text.expectEditable("one\n");
  await text.type("X", 0);
  await expectKept(request, "Xone\n");
  await text.closeTab();
  await text.answerClosing("Keep for later");

  await app.header.choose(COMMAND);
  await expect(list.file(FILE)).toBeVisible();
  await list.discard(FILE, "Cancel");
  await list.open(FILE);
  await text.expectText("Xone\n");

  await app.header.choose(COMMAND);
  await list.discard(FILE, "Discard changes");
  await expect(list.file(FILE)).toBeHidden();
  await list.close();
  await expectNothingKept(request);
  expect(readEdited(FILE)).toBe("one\n");
  await app.header.openMenu();
  await expect(appMenu).toBeHidden();
});
