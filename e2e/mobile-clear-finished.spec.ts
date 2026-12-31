import { existsSync } from "node:fs";
import { join } from "node:path";
import { setWritable } from "./fixtures/folder-access.ts";
import { shown } from "./fixtures/shown-path.ts";
import { expect, test } from "./fixtures/test.ts";
import { WORK_ROOT } from "./fixtures/work-root.ts";
import { clearFinishedButton, expectClearFinishedOnHeadingRow } from "./pages/clear-finished-button.ts";
import { FdashApp } from "./pages/fdash-app.ts";

/**
 * "Clear finished" on a phone (the feature module `clear-finished`, owner decision 2026-12-21):
 * the button on the jobs panel's heading row removes the done jobs and keeps the failed one.
 */

async function copyDraft(app: FdashApp, name: string): Promise<void> {
  await app.single.longPressRow(name);
  await app.single.action("Copy to clipboard");
}

test("Clear finished on the jobs panel's heading row removes the done job and keeps the failed one", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await app.openSingle();
  await app.single.goTo("/work/src");
  await app.single.expectFolder("src");
  await copyDraft(app, "a.txt");
  const target = join(WORK_ROOT, "dst");
  const failed = shown('Copy "a.txt" to /work/dst');
  const done = shown('Copy "b.txt" to /work/dst');
  await app.single.goTo("/work/dst");
  await app.single.expectFolder("dst");
  setWritable(target, false);
  try {
    await app.single.touch.tap(app.jobsBar.button("Copy · a.txt", "Start"));
    await expect(app.jobsBar.details(failed)).toHaveAccessibleName(/: Failed/);
  } finally {
    setWritable(target, true);
  }
  // Copied only now: one clipboard waits at a time.
  await app.single.goTo("/work/src");
  await app.single.expectFolder("src");
  await copyDraft(app, "b.txt");
  await app.single.goTo("/work/dst");
  await app.single.expectFolder("dst");
  await app.single.touch.tap(app.jobsBar.button("Copy · b.txt", "Start"));
  await expect.poll(() => existsSync(join(WORK_ROOT, "dst/b.txt"))).toBe(true);

  await app.single.touch.tap(app.jobs.toggle);
  await app.jobs.expectPanelAboveStatusLine();
  await app.jobs.expectRows("Finished", [done]);
  await expectClearFinishedOnHeadingRow(app.jobs);
  await app.single.touch.tap(clearFinishedButton(app.jobs));
  await app.jobs.expectRows("Finished", []);
  await app.jobs.expectRows("Pending", [failed]);
  await expect(clearFinishedButton(app.jobs)).toBeDisabled();
  await app.jobs.expectNoSidewaysScroll();
});
