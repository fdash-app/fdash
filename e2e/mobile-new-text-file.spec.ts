import { expect, test } from "./fixtures/test.ts";
import { workNames } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";

/** "New text file" on a phone: from the action bar's New, the form is a sheet, the cursor goes to the file. */
const FORM = "New text file";

test("New on the action bar makes a text file and puts the cursor on it", async ({ page }) => {
  const app = new FdashApp(page);
  await app.openSingle();
  await app.single.goTo("/work/src");
  await app.single.expectFolder("src");
  const before = workNames("src");
  await app.single.action("New");
  await app.menus.expectItems("New", ["Folder", "Text file"]);
  await app.menus.choose("New", "Text file");

  await app.plugins.fillField(FORM, "Name", "a.txt");
  await app.plugins.expectRefused(FORM, "Name", "An entry with this name exists");
  await app.plugins.expectFormBlocked(FORM);
  await app.plugins.fillField(FORM, "Name", "poznámky.md");
  await app.plugins.confirmForm(FORM);
  await expect.poll(() => workNames("src")).toEqual([...before, "poznámky.md"].sort());
  await app.single.expectCursor("poznámky.md");
});
