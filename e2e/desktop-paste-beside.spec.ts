import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "./fixtures/test.ts";
import { WORK_ROOT } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";

/**
 * A copy pasted into the folder of its source makes a copy beside it (owner decision 2027-01-01, brief 7.6);
 * a cut pasted there is refused as before.
 */

const read = (name: string) => readFileSync(join(WORK_ROOT, "src", name), "utf8");

test("Ctrl+C and Ctrl+V in one folder make - Copy, again - Copy (2); a cut stays refused", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await app.open("/?path=/work/src");
  await app.left.expectFolder("src");

  for (const name of ["a - Copy.txt", "a - Copy (2).txt"]) {
    await app.left.click("a.txt");
    await app.press("Control+c");
    await app.clipboard.expectDrafts(["Copy · a.txt"]);
    await app.press("Control+v");
    await expect(app.left.row(name)).toBeVisible();
    expect(read(name)).toBe("A");
    await app.clipboard.expectDrafts([]);
  }

  await app.left.click("a.txt");
  await app.press("Control+x");
  await app.clipboard.expectDrafts(["Move · a.txt"]);
  await app.press("Control+v");
  await app.clipboard.expectDrafts(["Move · a.txt"]);
  await expect(app.notice).toContainText("cannot be copied or moved into itself or the folder it is in");
  expect(read("a.txt")).toBe("A");
});
