import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { shown } from "./fixtures/shown-path.ts";
import { expect, test } from "./fixtures/test.ts";
import { WORK_ROOT, workNames, writeManyFiles } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { ListScrollbar } from "./pages/list-scrollbar.ts";
import { pressControlOnLayout } from "./pages/press-on-layout.ts";
import { UNDO, UndoDialog } from "./pages/undo-dialog.ts";

/**
 * Undo with a mouse and keys (the feature module `undo`, ADR-0055): a finished job's chip and row lead with Undo, Ctrl+Z
 * in a file list is for the last job; the preview says what goes back and what stays, and only its button starts the undo.
 */
const read = (path: string) => readFileSync(join(WORK_ROOT, path), "utf8");
const MOVED = shown('Move "a.txt" to /work/dst');

async function moveA(app: FdashApp): Promise<void> {
  await app.open();
  await app.right.goTo("/work/dst");
  await app.right.expectFolder("dst");
  await app.left.goTo("/work/src");
  await app.left.expectFolder("src");
  await app.left.click("a.txt");
  await app.press("F6");
  await app.fileDialog.confirm("Move");
  await app.fileDialog.expectClosed("Move");
  await expect.poll(() => existsSync(join(WORK_ROOT, "dst/a.txt"))).toBe(true);
}

test("a move goes back from its chip, after a preview that changes nothing by itself, and forth again", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await moveA(app);
  await app.jobsBar.button(MOVED, UNDO).click();
  const undo = new UndoDialog(page, MOVED);
  await undo.expectSummary("1 item goes back.");
  await expect(undo.step(shown("Move /work/dst/a.txt to /work/src/a.txt"))).toBeChecked();
  await undo.cancel();
  expect(read("dst/a.txt")).toBe("A");

  await app.jobs.open();
  await app.jobs.run(MOVED, UNDO);
  await undo.confirmButton("Undo 1 item").click();
  await expect(undo.dialog).toBeHidden();
  await app.jobs.expectStatus(`Undo: ${MOVED}`, "1 item went back");
  await app.jobs.expectStatus(/^Move "a.txt"/, "Undone");
  expect(read("src/a.txt")).toBe("A");
  expect(workNames("dst")).toEqual(["c.txt"]);
  await expect(app.jobs.action(MOVED, UNDO)).toHaveCount(0);

  await app.jobs.run(`Undo: ${MOVED}`, UNDO);
  const redo = new UndoDialog(page, MOVED, "Redo");
  await redo.confirmButton("Redo 1 item").click();
  await app.jobs.expectStatus(`Redo: ${MOVED}`, "Done");
  expect(read("dst/a.txt")).toBe("A");
  await expect(app.jobs.action(MOVED, UNDO)).toBeVisible();
});

test("Ctrl+Z previews the undo of the last job; what the user did meanwhile stays", async ({ page }) => {
  const app = new FdashApp(page);
  await moveA(app);
  // The user makes a new file at the old place: it is never overwritten.
  writeFileSync(join(WORK_ROOT, "src/a.txt"), "mine");
  await app.left.click("b.txt");
  await app.press("Control+z");
  const undo = new UndoDialog(page, MOVED);
  await undo.expectSummary("Nothing is left to undo. 1 stays as it is.");
  await undo.expectStays(shown("/work/dst/a.txt"), "Its old place is taken by another item.");
  await undo.confirmButton("Close").click();
  expect([read("src/a.txt"), read("dst/a.txt")]).toEqual(["mine", "A"]);
});

test("Ctrl+Z is the key labelled Z also on a German or Czech keyboard", async ({ page }) => {
  const app = new FdashApp(page);
  await moveA(app);
  await app.left.click("b.txt");
  const undo = new UndoDialog(page, MOVED);
  // It is where a US keyboard has Y.
  await pressControlOnLayout(page, "z", "KeyY");
  await undo.expectSummary("1 item goes back.");
});

test("Ctrl+Z names a newer job that cannot be undone; in the jobs list it is for the row with the focus", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await moveA(app);
  const undo = new UndoDialog(page, MOVED);
  await app.left.click("b.txt");
  await app.press("Control+z");
  await undo.expectFocused("Cancel");
  await undo.cancel();
  await app.press("F8");
  await app.fileDialog.expectOpen("Delete");
  await app.press("Enter");
  await app.fileDialog.expectClosed("Delete");
  await expect.poll(() => existsSync(join(WORK_ROOT, "src/b.txt"))).toBe(false);
  await app.jobs.open();
  await app.jobs.expectStatus('Delete "b.txt"', "Done");
  await app.jobs.close();
  await app.press("Control+z");
  await undo.expectSummary('The last job, Delete "b.txt", cannot be undone. This is the one before it.');
  await undo.expectFocused("Cancel");
  await undo.cancel();

  await app.jobs.open();
  await app.jobs.action(MOVED, UNDO).focus();
  await app.press("Control+z");
  await undo.expectSummary("1 item goes back.");
  await undo.expectNotSaid("cannot be undone");
  await undo.cancel();
  expect(read("dst/a.txt")).toBe("A");
});

test("the rows that come back leave the list where it is, with its cursor", async ({ page }) => {
  writeManyFiles("many", 150);
  const app = new FdashApp(page);
  await app.open();
  await app.right.goTo("/work/dst");
  await app.right.expectFolder("dst");
  await app.left.goTo("/work/many");
  await app.left.expectFolder("many");
  const list = new ListScrollbar(app.left.list);
  await list.dragTo(1);
  await app.left.click("file-140.txt");
  await app.press("F6");
  await app.fileDialog.confirm("Move");
  await app.fileDialog.expectClosed("Move");
  // The rest and the parent row.
  await list.expectReal(150);
  await list.dragTo(0.4);
  await list.expectReal(150);
  const top = await list.topRow();
  const cursor = await app.left.cursor();

  const label = shown('Move "file-140.txt" to /work/dst');
  await app.jobsBar.button(label, UNDO).click();
  await new UndoDialog(page, label).confirmButton("Undo 1 item").click();
  await list.expectReal(151);
  expect(await list.topRow()).toBe(top);
  await app.left.expectCursor(cursor);
});
