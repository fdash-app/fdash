import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { shown } from "./fixtures/shown-path.ts";
import { expect, test } from "./fixtures/test.ts";
import { WORK_ROOT } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";

/**
 * The clipboard (brief 11.5, M4; owner decision 2026-12-20, MiXplorer style): Ctrl+C and Ctrl+X
 * store a draft on the server, which waits with the jobs as a chip on the jobs bar and a row "Not
 * started" in the jobs panel with Start (an icon) and an X. Start or Ctrl+V turns the waiting job
 * itself into the copy or move, with the same id, a copy as well as a cut (owner decision
 * 2026-12-21); a new copy or cut replaces the waiting one (owner decision 2026-12-31).
 */

const read = (path: string) => readFileSync(join(WORK_ROOT, path), "utf8");

async function openWork(app: FdashApp): Promise<void> {
  await app.open();
  await app.right.goTo("/work/dst");
  await app.right.expectFolder("dst");
  await app.left.goTo("/work/src");
  await app.left.expectFolder("src");
}

test("Copy waits as a job that is not started; Start turns that same job into the copy; X discards", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await openWork(app);
  await app.left.click("a.txt");
  await app.press("Control+c");
  await app.clipboard.expectDrafts(["Copy · a.txt"]);
  // The corner shows outcomes only: no card for a job that has not started.
  await app.jobsBar.expectChips(["Copy · a.txt"]);
  await expect(app.jobs.card("Copy · a.txt")).toBeHidden();
  const waiting = await app.jobsBar.jobId("Copy · a.txt");

  // Go elsewhere in the same panel, then start it from its chip.
  await app.left.goTo("/work/dst");
  await app.left.expectFolder("dst");
  await app.jobsBar.button("Copy · a.txt", "Start").click();
  // The same chip, the same job, now named with its target: no second job, nothing waits.
  await expect.poll(() => app.jobsBar.chipJobIds()).toEqual([waiting]);
  await expect(app.left.row("a.txt")).toBeVisible();
  expect(read("dst/a.txt")).toBe("A");
  await app.clipboard.expectDrafts([]);
  await app.jobs.open();
  await app.jobs.expectRows("Pending", []);
  await app.jobs.expectRows("Finished", [shown('Copy "a.txt" to /work/dst')]);
  expect(await app.jobs.jobId(shown('Copy "a.txt" to /work/dst'))).toBe(waiting);
  await app.jobs.close();
  await app.jobsBar.expectChips([]);

  // X discards a waiting copy.
  await app.left.goTo("/work/src");
  await app.left.expectFolder("src");
  await app.left.click("b.txt");
  await app.press("Control+c");
  await app.clipboard.expectDrafts(["Copy · b.txt"]);
  await app.clipboard.discard("Copy · b.txt");
  await app.clipboard.expectDrafts([]);
  await app.jobsBar.expectChips([]);
});

test("a new Ctrl+C replaces the clipboard, pastes once with Ctrl+V; then Ctrl+V does nothing", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await openWork(app);

  await app.left.click("a.txt");
  await app.press("Control+c");
  await app.clipboard.expectDrafts(["Copy · a.txt"]);

  // Copying again replaces what waits, without a question; both files are selected for one copy.
  await app.left.click("b.txt");
  await app.press("Control+c");
  await app.clipboard.expectDrafts(["Copy · b.txt"]);
  await app.left.click("a.txt", ["Control"]);
  await app.left.click("b.txt", ["Control"]);
  await app.press("Control+c");
  await app.clipboard.expectDrafts(["Copy · a.txt, b.txt"]);

  // Ctrl+V pastes the draft into the active panel's folder; the draft is used up by it.
  await app.press("Tab");
  await app.right.expectFocused();
  await app.press("Control+v");
  await expect(app.right.row("a.txt")).toBeVisible();
  await expect(app.right.row("b.txt")).toBeVisible();
  expect(read("dst/b.txt")).toBe("B");
  await app.clipboard.expectDrafts([]);

  // With nothing left on the clipboard, Ctrl+V elsewhere does nothing: another copy is copied again.
  await app.right.goTo("/work");
  await app.right.expectFolder("work");
  await app.press("Control+v");
  await app.jobsBar.expectChips([]);
  await app.jobs.open();
  await app.jobs.expectRows("Finished", [shown("Copy 2 items to /work/dst")]);
  await app.jobs.close();
  expect(existsSync(join(WORK_ROOT, "a.txt"))).toBe(false);
});

test("cuts with Ctrl+X; Start moves, and a cut draft is consumed by its first paste", async ({ page }) => {
  const app = new FdashApp(page);
  await openWork(app);
  await app.left.click("a.txt");
  await app.press("Control+c");
  await app.clipboard.expectDrafts(["Copy · a.txt"]);

  // A cut replaces a copy.
  await app.left.click("b.txt");
  await app.press("Control+x");
  await app.clipboard.expectDrafts(["Move · b.txt"]);

  // Where nothing can be written, Start is disabled.
  await app.press("Tab");
  await app.right.expectFocused();
  await app.right.goTo("/archive");
  await app.right.expectFolder("archive");
  await expect(app.jobsBar.button("Move · b.txt", "Start")).toBeDisabled();
  await app.right.goTo("/work/dst");
  await app.right.expectFolder("dst");

  await app.clipboard.start("Move · b.txt");
  await expect(app.right.row("b.txt")).toBeVisible();
  await expect(app.left.row("b.txt")).toBeHidden();
  expect(existsSync(join(WORK_ROOT, "src", "b.txt"))).toBe(false);
  await app.clipboard.expectDrafts([]);
});

test("the clipboard survives a reload", async ({ page }) => {
  const app = new FdashApp(page);
  await openWork(app);
  await app.left.click("a.txt");
  await app.press("Control+c");
  await app.left.click("c.txt");
  await app.press("Control+c");
  await app.clipboard.expectDrafts(["Copy · c.txt"]);

  await app.reload();
  await app.clipboard.expectDrafts(["Copy · c.txt"]);
});
