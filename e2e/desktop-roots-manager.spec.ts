import { expect, test } from "./fixtures/test.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { clearRootChoices, RootsManagerSettings } from "./pages/roots-manager-settings.ts";

/**
 * Locations (docs/progress/roots-manager-plan.md, part 1): a hidden root leaves every choice and nothing
 * else, and a root has the user's name wherever the app names it.
 */

test.beforeEach(async ({ request }) => {
  await clearRootChoices(request);
});

test.afterEach(async ({ request }) => {
  await clearRootChoices(request);
});

test("hides a root from its menu, keeps it hidden, and shows it again from the settings", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const roots = new RootsManagerSettings(page, app);
  await app.open();
  await roots.hideFromMenu("media");
  await expect(app.left.rows).toHaveCount(2);
  await expect(app.left.row("media")).toBeHidden();

  await page.reload();
  await expect(app.left.rows).toHaveCount(2);
  // Nothing is disconnected: its address still opens it.
  await app.left.goTo("/media");
  await expect(app.left.row("Movies")).toBeVisible();

  await roots.open();
  await expect(roots.shown("media")).not.toBeChecked();
  await roots.shown("media").click();
  await expect(roots.shown("media")).toBeChecked();
  await app.settings.close();
  await app.left.goTo("/");
  await expect(app.left.rows).toHaveCount(3);
});

test("shows the user's name of a root in the list and its path, and takes the original back", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const roots = new RootsManagerSettings(page, app);
  await app.open();
  await roots.open();
  await roots.rename("work", "Projects");
  await expect(roots.row("Projects")).toHaveAccessibleDescription(/Original name: “work”/);
  await app.settings.close();

  await app.left.openWithDoubleClick("Projects");
  await expect(roots.crumb("Projects")).toBeVisible();
  await roots.expectPlace("Projects");

  await roots.open();
  await roots.useOriginalName("Projects");
  await expect(roots.row("work")).toBeVisible();
});

test("keeps the settings reachable and the home folder working with every root hidden", async ({ page }) => {
  const app = new FdashApp(page);
  const roots = new RootsManagerSettings(page, app);
  await app.open();
  await app.left.goTo("/media/Movies");
  await roots.setHome("Movies");
  await roots.open();
  for (const name of ["media", "work", "archive"]) await roots.shown(name).click();
  for (const name of ["media", "work", "archive"]) await expect(roots.shown(name)).not.toBeChecked();
  await app.settings.close();

  await app.left.goTo("/");
  await expect(app.left.status).toHaveText("Every location is hidden. The settings show them again.");
  await roots.goHome();
  await roots.expectAllHidden(false);
  await expect(roots.crumb("Movies")).toBeVisible();
  await roots.open();
  await expect(roots.row("media")).toBeVisible();
});

test("is found by the search of the settings, by its name and by the names of the roots", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const roots = new RootsManagerSettings(page, app);
  await app.open();
  await roots.openFromSearch("locations", "Locations");
  await app.settings.close();
  await roots.openFromSearch("archive", "archive");
  await expect(roots.row("archive")).toBeVisible();
});
