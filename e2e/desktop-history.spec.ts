import { expect, test } from "./fixtures/test.ts";
import { FdashApp } from "./pages/fdash-app.ts";

/** Back and Forward across both panels of the dual layout (brief 11.12). */

test("switching panels adds no entry; Back returns each panel to its folder and activates it", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await app.history.open("/");
  await app.left.goTo("/work/src");
  await app.left.expectFolder("src");
  await app.right.goTo("/media");
  await app.right.expectFolder("media");
  await app.history.expectAddress("/?path=/media");
  // A click in the left panel makes it active: the address follows, no entry is added.
  await app.left.click("a.txt");
  await app.history.expectAddress("/?path=/work/src");
  await app.history.back();
  await app.right.expectFolder("Locations");
  await app.left.expectFolder("src");
  await app.history.expectAddress("/");
  await app.history.back();
  await app.left.expectFolder("Locations");
  await app.history.forward();
  await app.left.expectFolder("src");
  await app.history.expectAddress("/?path=/work/src");
});

test("Alt+Left is a folder change the browser's Back undoes", async ({ page }) => {
  const app = new FdashApp(page);
  await app.history.open("/");
  await app.showFolder("/work", "work");
  await app.left.openWithDoubleClick("src");
  await app.left.expectFolder("src");
  await app.press("Alt+ArrowLeft");
  await app.left.expectFolder("work");
  await app.history.expectAddress("/?path=/work");
  await app.history.back();
  await app.left.expectFolder("src");
  // The tab's own history stays in step: Alt+Left goes to work again, Alt+Right back to src.
  await app.press("Alt+ArrowLeft");
  await app.left.expectFolder("work");
  await app.press("Alt+ArrowRight");
  await app.left.expectFolder("src");
});

test("Back closes an open dialog before it changes folders", async ({ page }) => {
  const app = new FdashApp(page);
  await app.history.open("/");
  await app.showFolder("/work/src", "src");
  await app.openSettings();
  await expect(app.settings.dialog).toBeVisible();
  await app.history.back();
  await expect(app.settings.dialog).toBeHidden();
  await app.left.expectFolder("src");
  await app.history.back();
  await app.left.expectFolder("Locations");
});

test("an address that is loading still opens when a dialog closes meanwhile", async ({ page }) => {
  const app = new FdashApp(page);
  await app.history.open("/?path=/work");
  await app.any.expectFolder("work");
  await app.press("F7");
  await app.fileDialog.expectOpen("New folder");
  await app.history.openAndPress("/?path=/work/src", "Escape");
  await app.any.expectFolder("src");
});

test("Back goes to the folder before when a dialog closed while an address was loading that shows nothing", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await app.history.open("/?path=/work");
  await app.left.goTo("/work/src");
  await app.left.expectFolder("src");
  await app.press("F7");
  await app.fileDialog.expectOpen("New folder");
  await app.history.stayAndPress("/?path=/media", "Escape");
  await expect(app.fileDialog.named("New folder")).toBeHidden();
  await app.history.back();
  await app.left.expectFolder("work");
});

test("one Back closes one dialog after an address that showed nothing", async ({ page }) => {
  const app = new FdashApp(page);
  await app.history.open("/?path=/work");
  await app.left.goTo("/work/src");
  await app.left.expectFolder("src");
  // As a link to write an e-mail: the page is about to go, and stays.
  await app.history.stayAndPress("/?path=/media");
  await app.press("Shift+F10");
  await app.menus.chooseIn("File actions", "New", "Folder");
  await app.fileDialog.expectOpen("New folder");
  await app.history.back();
  await app.fileDialog.expectClosed("New folder");
  await app.left.expectFolder("src");
  await app.history.back();
  await app.left.expectFolder("work");
});

test("one Back changes the folder after a reload with a dialog open", async ({ page }) => {
  const app = new FdashApp(page);
  await app.history.open("/?path=/work");
  await app.left.goTo("/work/src");
  await app.left.expectFolder("src");
  await app.openSettings();
  await expect(app.settings.dialog).toBeVisible();
  await app.history.reload();
  await expect(app.settings.dialog).toBeHidden();
  await app.left.expectFolder("src");
  await app.history.back();
  await app.left.expectFolder("work");
});
