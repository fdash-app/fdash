import { shown } from "./fixtures/shown-path.ts";
import { expect, test } from "./fixtures/test.ts";
import { workNames } from "./fixtures/work-root.ts";
import { FINGER } from "./pages/embedded-targets.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { UNDO, UndoDialog } from "./pages/undo-dialog.ts";

/** Undo on a phone (the feature module `undo`, ADR-0055): finger-sized on the row, and the preview is a sheet. */
test("a new folder goes away again from the jobs list, with a finger", async ({ page }) => {
  const app = new FdashApp(page);
  await app.openSingle();
  await app.single.goTo("/work/src");
  await app.single.expectFolder("src");
  await app.single.action("New");
  await app.menus.choose("New", "Folder");
  await app.fileDialog.fillName("New folder", "Trip");
  await app.fileDialog.confirm("New folder");
  await app.fileDialog.expectClosed("New folder");
  await expect(app.single.row("Trip")).toBeVisible();
  const label = 'Create folder "Trip"';
  await app.single.touch.tap(app.jobs.toggle);
  await app.jobs.expectRowTargets(label, UNDO, "Remove", FINGER);
  await app.single.touch.tap(app.jobs.action(label, UNDO));
  const undo = new UndoDialog(page, label);
  await expect(undo.step(shown("Remove /work/src/Trip"))).toBeChecked();
  await app.single.touch.tap(undo.confirmButton("Undo 1 item"));
  await expect(undo.dialog).toBeHidden();
  await app.jobs.expectStatus(/^Create folder/, "Undone");
  expect(workNames("src")).toEqual(["a.txt", "b.txt", "c.txt"]);
});
