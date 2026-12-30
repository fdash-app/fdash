import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "./fixtures/test.ts";
import { WORK_ROOT, workNames } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";

/** "New text file" of the built-in plugin text-editor (ADR-0061, 5), and the cursor on what was made. */
const FILE_MENU = "File actions";
const FORM = "New text file";
const TAKEN = "An entry with this name exists";

test("makes an empty file with the typed name and puts the cursor on it", async ({ page }) => {
  writeFileSync(join(WORK_ROOT, "src", "taken.txt"), "old");
  const app = new FdashApp(page);
  await app.open();
  await app.left.goTo("/work/src");
  await app.left.expectFolder("src");
  const before = workNames("src");
  await app.left.click("a.txt");
  await app.left.list.press("Shift+F10");
  await app.menus.chooseIn(FILE_MENU, "New", "Text file");

  // The field starts empty; a name that is taken or cannot be one is refused while the form is open.
  await app.plugins.expectField(FORM, "Name", "");
  await app.plugins.fillField(FORM, "Name", "taken.txt");
  await app.plugins.expectRefused(FORM, "Name", TAKEN);
  await app.plugins.expectFormBlocked(FORM);
  await app.plugins.fillField(FORM, "Name", "..");
  await app.plugins.expectFormBlocked(FORM);

  // Any other name is taken as it is, without an extension too.
  await app.plugins.fillField(FORM, "Name", "shopping list");
  await app.plugins.submitByEnter(FORM, "Name");
  await expect.poll(() => workNames("src")).toEqual([...before, "shopping list"].sort());
  await app.left.expectCursor("shopping list");
});

test("New folder puts the cursor on the folder it made", async ({ page }) => {
  const app = new FdashApp(page);
  await app.open();
  await app.left.goTo("/work/src");
  await app.left.expectFolder("src");
  await app.left.click("c.txt");
  await app.press("F7");
  await app.fileDialog.fillName("New folder", "zzz");
  await app.fileDialog.confirm("New folder");
  await app.left.expectCursor("zzz");
});
