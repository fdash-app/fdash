import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "@playwright/test";
import {
  clipboardAsked,
  clipboardClears,
  DESKTOP_ROOT,
  desktopExecutable,
  launchDesktopApp,
  otherProgramCopies,
  prepareDesktopTree,
} from "../fixtures/desktop-app.ts";
import { zipBytes } from "../fixtures/zip-file.ts";
import { FdashApp } from "../pages/fdash-app.ts";

/**
 * Files in the computer's clipboard (ADR-0063): the app records what it would write and reads what a test puts
 * there, so the clipboard of who runs the test is never touched. A packaged app has the real one, so these tests
 * are of the repository's alone.
 */
test("files are copied, cut and pasted through the computer's clipboard, with no draft", async () => {
  // eslint-disable-next-line playwright/no-skipped-test -- a packaged app has no recorder and would use the real clipboard; the run of the repository has the test.
  test.skip(desktopExecutable(test.info().config.metadata) !== undefined, "a packaged app has no recorder");
  const { dataDir } = prepareDesktopTree();
  const work = join(DESKTOP_ROOT, "work");
  for (const folder of ["clip", "second"]) mkdirSync(join(work, folder));
  for (const name of ["a.txt", "b.txt"]) writeFileSync(join(work, "clip", name), name);
  writeFileSync(
    join(work, "clip", "old.zip"),
    zipBytes({ "inside.txt": "from the archive", "sub/deep.txt": "deeper" }),
  );
  const there =
    (...of: string[]) =>
    () =>
      of.every((path) => existsSync(join(work, path)));
  const { app: electron, page } = await launchDesktopApp(dataDir);
  try {
    const app = new FdashApp(page);
    await expect(app.left.row("big")).toBeVisible({ timeout: 30_000 });
    await app.left.goTo("/work/target");
    await app.left.expectFolder("target");
    await app.press("Control+v");
    await app.messages.expectInfo("There are no files in the clipboard.");

    await app.left.goTo("/work/clip");

    await app.left.expectFolder("clip");
    await app.left.click("a.txt", ["Control"]);
    await app.left.click("b.txt", ["Control"]);
    await app.press("Control+c");
    await app.messages.expectInfo("Copied 2 items to the clipboard.");
    expect(clipboardAsked(dataDir).at(-1)).toMatchObject({
      how: "clipboard.write",
      mode: "copy",
      paths: [join(work, "clip", "a.txt"), join(work, "clip", "b.txt")],
    });
    // No draft waits with the jobs.
    expect(await app.jobsBar.chipJobIds()).toEqual([]);

    // The files are still there after a paste: each one makes its own job.
    await app.left.goTo("/work/target");
    await app.left.expectFolder("target");
    await app.press("Control+v");
    await expect.poll(there("target/a.txt", "target/b.txt")).toBe(true);
    await app.left.goTo("/work/second");
    await app.left.expectFolder("second");
    await app.press("Control+v");
    await expect.poll(there("second/a.txt", "second/b.txt")).toBe(true);
    await expect.poll(async () => (await app.jobsBar.chipJobIds()).length).toBe(2);

    // A cut moves, and is used up.
    await app.left.goTo("/work/clip");
    await app.left.expectFolder("clip");
    await app.left.click("a.txt");
    await app.press("Control+x");
    await app.messages.expectInfo("Cut 1 item to the clipboard.");
    await app.left.goTo("/work/docs");
    await app.left.expectFolder("docs");
    await app.press("Control+v");
    await expect.poll(there("docs/a.txt")).toBe(true);
    await expect.poll(() => existsSync(join(work, "clip", "a.txt"))).toBe(false);
    await expect.poll(() => clipboardClears(dataDir)).toEqual([{ how: "clipboard.clear", cleared: true }]);
    await app.press("Control+v");
    await app.messages.expectInfo("There are no files in the clipboard.");

    // Another program's copy, and one that names a file that is gone.
    otherProgramCopies(dataDir, "copy", [join(work, "docs", "readme.txt")]);
    await app.left.goTo("/work/target");
    await app.left.expectFolder("target");
    await app.press("Control+v");
    await expect.poll(there("target/readme.txt")).toBe(true);
    // Its end is said too, which would cover what comes next.
    await app.messages.expectStartsWith('Done: Copy "readme.txt"');
    otherProgramCopies(dataDir, "copy", [join(work, "docs", "a.txt"), join(work, "docs", "gone.txt")]);
    await app.press("Control+v");
    await app.messages.expectInfo("Nothing was pasted: 1 item is no longer there.");
    expect(existsSync(join(work, "target", "a.txt"))).toBe(true);

    // Files in an archive have no path of the system: they are offered, and read when they are pasted. The
    // recorder reads them at once, through the app and the core, as another program would.
    await app.left.goTo("/work/clip");
    await app.left.expectFolder("clip");
    await app.left.openWithDoubleClick("old.zip");
    await app.left.click("sub", ["Control"]);
    await app.left.click("inside.txt", ["Control"]);
    await app.press("Control+c");
    await app.messages.expectInfo("Copied 2 items to the clipboard.");
    expect(clipboardAsked(dataDir).at(-1)).toMatchObject({
      how: "clipboard.offer",
      files: [
        { name: "sub", folder: true },
        { name: "inside.txt", folder: false, text: "from the archive" },
        { name: "sub/deep.txt", folder: false, text: "deeper" },
      ],
    });
    // fdash itself pastes from its record, with a job.
    await app.left.goTo("/work/second");
    await app.left.expectFolder("second");
    await app.press("Control+v");
    await expect.poll(there("second/inside.txt", "second/sub/deep.txt")).toBe(true);
  } finally {
    await electron.close();
  }
});
