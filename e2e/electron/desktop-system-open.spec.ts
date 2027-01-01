import { join } from "node:path";
import { expect, test } from "@playwright/test";
import {
  DESKTOP_ROOT,
  desktopExecutable,
  launchDesktopApp,
  prepareDesktopTree,
  systemAsked,
} from "../fixtures/desktop-app.ts";
import { writeMediaFiles } from "../fixtures/media-files.ts";
import { DesktopBridgeReach } from "../pages/desktop-bridge.ts";
import { FdashApp } from "../pages/fdash-app.ts";
import { waitFrames } from "../pages/frames.ts";
import { holdKey } from "../pages/held-key.ts";

const SHOW = process.platform === "win32" ? "Show in Explorer" : "Show in file manager";

/**
 * Files in the system's programs (ADR-0062): the app records what it would ask of the system, so
 * nothing is started. A packaged app has no recorder, so these tests are of the repository's alone.
 */
test("Enter and a double click give a file to the system, the menu shows it, a page cannot", async () => {
  // eslint-disable-next-line playwright/no-skipped-test -- a packaged app has no recorder and would ask the system; the run of the repository has the test.
  test.skip(desktopExecutable(test.info().config.metadata) !== undefined, "a packaged app has no recorder");
  const { dataDir } = prepareDesktopTree();
  writeMediaFiles(join(DESKTOP_ROOT, "work", "media"));
  const readme = join(DESKTOP_ROOT, "work", "docs", "readme.txt");
  const asked = { how: "open", osPath: readme, kind: "file", mayRun: false };
  const { app: electron, page } = await launchDesktopApp(dataDir);
  try {
    const app = new FdashApp(page);
    await expect(app.left.row("big")).toBeVisible({ timeout: 30_000 });
    await app.left.goTo("/work");
    await app.left.click("docs");
    // Held over the folder, and on over the file it lands on: nothing is asked of the system.
    await holdKey(page, "Enter", async () => {
      await app.left.expectFolder("docs");
      await waitFrames(page, 5);
    });
    expect(systemAsked(dataDir)).toEqual([]);
    await app.left.cursorTo("readme.txt");
    await app.press("Enter");
    await expect.poll(() => systemAsked(dataDir)).toEqual([asked]);
    await app.left.openWithDoubleClick("readme.txt");
    await expect.poll(() => systemAsked(dataDir)).toEqual([asked, asked]);

    await app.press("Shift+F10");
    await app.menus.choose("File actions", SHOW);
    await expect.poll(() => systemAsked(dataDir)).toEqual([asked, asked, { ...asked, how: "reveal" }]);

    // A plugin's page has no bridge to the main process.
    await app.left.goTo("/work/media");
    await app.left.click("a-red.png");
    await app.press("F3");
    await app.viewers.expectOpen("a-red.png", "Image viewer");
    await new DesktopBridgeReach(page).expectNoneFromFrames();
    expect(systemAsked(dataDir)).toHaveLength(3);
  } finally {
    await electron.close();
  }
});
