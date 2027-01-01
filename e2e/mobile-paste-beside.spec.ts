import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "./fixtures/test.ts";
import { WORK_ROOT } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";

/** Paste of the phone in the folder of the copied item makes a copy beside it (owner decision 2027-01-01). */

test("Copy and Paste in one folder make - Copy", async ({ page }) => {
  const app = new FdashApp(page);
  await app.openSingle();
  await app.single.goTo("/work/src");
  await app.single.expectFolder("src");
  await app.single.tapRowIcon("a.txt");
  await app.single.action("Copy to clipboard");
  await app.single.action("Paste");
  await expect(app.single.row("a - Copy.txt")).toBeVisible();
  expect(readFileSync(join(WORK_ROOT, "src", "a - Copy.txt"), "utf8")).toBe("A");
});
