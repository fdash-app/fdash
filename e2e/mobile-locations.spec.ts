import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { WORK_ROOT } from "./fixtures/run-folders.ts";
import { expect, test } from "./fixtures/test.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { clearLocations, LocationsSettings } from "./pages/locations-settings.ts";

/** Locations on a phone: the page hides, shows and renames a root. */

test.beforeEach(async ({ request }) => {
  await clearLocations(request);
});

test.afterEach(async ({ request }) => {
  await clearLocations(request);
});

test("hides, renames and shows a root again from the settings", async ({ page }) => {
  const app = new FdashApp(page);
  const roots = new LocationsSettings(page, app);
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

test("adds a folder from the settings, opens it from the overview and removes it", async ({ page }) => {
  const folder = join(WORK_ROOT, "phone", "camera");
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, "keep.txt"), "stays");
  const app = new FdashApp(page);
  const roots = new LocationsSettings(page, app);
  await app.open();
  await roots.open();
  await roots.add("work", ["phone", "camera"]);
  await app.settings.close();
  await app.left.openWithDoubleClick("camera");
  await expect(app.left.row("keep.txt")).toBeVisible();

  await roots.open();
  await roots.remove("camera");
  await expect(roots.row("camera")).toBeHidden();
  await app.settings.close();
  rmSync(join(WORK_ROOT, "phone"), { recursive: true, force: true });
});
