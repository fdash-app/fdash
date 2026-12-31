import { expect, test } from "./fixtures/test.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { clearRootChoices, RootsManagerSettings } from "./pages/roots-manager-settings.ts";

/** Locations on a phone: the page hides, shows and renames a root. */

test.beforeEach(async ({ request }) => {
  await clearRootChoices(request);
});

test.afterEach(async ({ request }) => {
  await clearRootChoices(request);
});

test("hides, renames and shows a root again from the settings", async ({ page }) => {
  const app = new FdashApp(page);
  const roots = new RootsManagerSettings(page, app);
  await app.open();
  await roots.open();
  await roots.shown("media").click();
  await roots.rename("work", "Projects");
  await app.settings.close();
  await expect(app.left.rows).toHaveCount(2);
  await expect(app.left.row("Projects")).toBeVisible();

  await roots.open();
  await roots.useOriginalName("Projects");
  await roots.shown("media").click();
  await app.settings.close();
  await expect(app.left.rows).toHaveCount(3);
});
