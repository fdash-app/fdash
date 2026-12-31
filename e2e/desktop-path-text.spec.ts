import { shown } from "./fixtures/shown-path.ts";
import { expect, test } from "./fixtures/test.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { pointOn } from "./pages/mouse.ts";

/**
 * Paths as the core's system writes them (`docs/architecture/addresses.md`): on a core that runs on Windows the path
 * bar, its text field and "Copy path" use `\`, and drives their letters.
 */

async function copyPath(app: FdashApp): Promise<void> {
  await app.mouse.rightClickAt(await pointOn(app.left.crumbs));
  await app.menus.choose("Path", "Copy path");
}

test("the path is edited and copied as the core's system writes it, and read back when pasted", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await app.allowClipboard();
  await app.open();
  await app.left.goTo("/work/src/");
  await app.left.expectFolder("src");
  await app.left.openPathField();
  await expect(app.left.pathField).toHaveValue(shown("/work/src"));
  await app.left.pathField.press("Escape");
  await copyPath(app);
  await app.expectClipboardText(shown("/work/src"));
  await app.left.goTo(shown("/work"));
  await app.left.expectFolder("work");
  await app.left.goTo(shown("/work/src"));
  await app.left.expectFolder("src");
  await app.left.goTo(shown("/"));
  await app.left.expectFolder("Locations");
});

test("a drive of a Windows core is shown, edited and copied with its letter", async ({ page }) => {
  // The roots answer of a core on Windows where the root `work` is a whole drive.
  await page.route("**/api/v1/roots", async (route) => {
    const answer = await route.fetch();
    const body = (await answer.json()) as Record<string, unknown>;
    const windowsPaths = { drives: [{ letter: "W", rootId: "work" }] };
    await route.fulfill({ response: answer, json: { ...body, windowsPaths } });
  });
  const app = new FdashApp(page);
  await app.allowClipboard();
  await app.open();
  await app.left.goTo("/work/src");
  await app.left.expectFolder("src");
  await copyPath(app);
  await app.expectClipboardText("W:\\src");
  await app.left.openPathField();
  await expect(app.left.pathField).toHaveValue("W:\\src");
});
