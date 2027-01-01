import { expect, test } from "./fixtures/test.ts";
import { removableDisk } from "./pages/disks.ts";
import { FdashApp } from "./pages/fdash-app.ts";

/** Disks that come and go by themselves, and the icon of a removable one (ADR-0066). */

test("a removable disk says what it is, and leaves and returns without a reload", async ({ page }) => {
  const app = new FdashApp(page);
  const disk = await removableDisk(page, "media");
  await app.open();
  await expect(app.left.rows).toHaveCount(3);
  await expect(app.left.row("media")).toHaveAccessibleDescription(/removable disk/);
  await expect(app.left.row("work")).not.toHaveAccessibleDescription(/removable disk/);

  disk.pull();
  await expect(app.left.rows).toHaveCount(2);
  await expect(app.left.row("media")).toBeHidden();

  disk.plug();
  await expect(app.left.rows).toHaveCount(3);
  await app.left.openWithDoubleClick("media");
  await expect(app.left.activeTab).toHaveAccessibleName(/removable disk/);
});
