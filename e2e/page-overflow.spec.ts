import { expect, test } from "./fixtures/test.ts";
import { DEEP_PATH, LONG_FILE_NAME, writeLongNames } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { atEveryWidth, WIDEST } from "./pages/page-fit.ts";

/**
 * The app never scrolls or overflows as a whole (owner requirement for M4, docs/testing.md), on
 * the desktop and the phone profile, in both layouts and at several widths: only inner areas
 * (lists, tab strips, dialogs, the jobs panel) scroll, and long names never widen the page.
 */

const DEEP_FOLDER = "fifth-level-folder";

test.beforeEach(() => {
  writeLongNames();
});

test("the roots overview and a folder with long names and a deep path", async ({ page }) => {
  const app = new FdashApp(page);
  await app.open();
  await atEveryWidth(app, () => app.expectNoPageOverflow());
  await app.showFolder(DEEP_PATH, DEEP_FOLDER);
  await app.expectEntry(LONG_FILE_NAME);
  await atEveryWidth(app, () => app.expectNoPageOverflow());
});

test("many tabs scroll inside their strip and never widen the page", async ({ page }) => {
  const app = new FdashApp(page);
  await app.open();
  await app.showFolder(DEEP_PATH, DEEP_FOLDER);
  // Tabs are at least `--fd-tab-min-width` wide: six of them are wider than the narrowest window.
  for (let opened = 0; opened < 5; opened += 1) await app.press("Alt+t");
  await atEveryWidth(app, () => app.expectNoPageOverflow());
});

test("the reload notice, the jobs and a clipboard draft", async ({ page }) => {
  const app = new FdashApp(page);
  await app.traffic.reportNewerServerBuild();
  await app.open();
  await expect(app.reloadButton).toBeVisible();
  await app.showFolder(DEEP_PATH, DEEP_FOLDER);
  await app.expectEntry(LONG_FILE_NAME);
  // Selecting the long name (selection mode with the action bar in the single layout), then
  // copying it shows a draft with the jobs. The jobs (the corner panel, the phone's sheet) are open
  // while the window changes its width.
  await app.press("End", "Insert");
  await app.jobs.open();
  await atEveryWidth(app, () => app.expectNoPageOverflow());
  await app.jobs.close();
  await app.press("Control+c");
  await app.clipboard.expectDrafts([`Copy · ${LONG_FILE_NAME}`]);
  await atEveryWidth(app, () => app.expectNoPageOverflow());
  // The jobs list with the long draft (its Start and X beside the name) never scrolls sideways.
  await app.jobs.open();
  await atEveryWidth(app, async () => {
    await app.expectNoPageOverflow();
    await app.jobs.expectNoSidewaysScroll();
  });
});

// The actions of each dialog stay in view at every width (owner 2026-12-21). Rename is no dialog
// on a desktop (it edits in the row, owner decision 2026-12-22); its phone dialog is New folder's.
// `from`: the width it is opened at. The dual layout also on the phone, where Bookmarks is a drawer in the single one.
const DIALOGS: {
  name: string;
  actions: string[];
  from: (app: FdashApp) => number;
  open: (app: FdashApp) => Promise<void>;
}[] = [
  {
    name: "Settings",
    actions: ["Close"],
    from: (app) => app.viewportWidth(),
    open: (app) => app.openSettings(),
  },
  { name: "New folder", actions: ["Cancel", "Create"], from: () => WIDEST, open: (app) => app.press("F7") },
  { name: "Delete", actions: ["Cancel", "Delete"], from: () => WIDEST, open: (app) => app.press("F8") },
  { name: "Copy to folder", actions: ["Cancel"], from: () => WIDEST, open: (app) => app.press("F5") },
  { name: "Bookmarks", actions: [], from: () => WIDEST, open: async (app) => void (await app.openPlaces()) },
];

// A test for each: all of them in one are over a thousand questions to the browser, too many for one test on a busy machine.
for (const { name, actions, from, open } of DIALOGS) {
  test(`the dialog "${name}" fits the window`, async ({ page }) => {
    const app = new FdashApp(page);
    await app.open();
    await app.showFolder(DEEP_PATH, DEEP_FOLDER);
    await app.resizeTo(from(app));
    await (await app.activeList()).focus();
    // Delete needs an entry under the cursor (the parent row has no actions).
    await app.cursorToFirstEntry();
    await open(app);
    const shown = app.dialog(name);
    await expect(shown).toBeVisible();
    await atEveryWidth(app, async () => {
      await app.expectNoPageOverflow();
      await app.dialogFrame.expectActionsPinned(shown, actions, false);
    });
    await app.press("Escape");
    await expect(shown).toBeHidden();
  });
}

test("the overflow check itself catches a shell that overflows or scrolls", async ({ page }) => {
  const app = new FdashApp(page);
  await app.open();
  await app.expectNoPageOverflow();
  await app.fit.breakForSelfTest("tall");
  await expect(app.expectNoPageOverflow()).rejects.toThrow(/content height/);
  await app.reload();
  await app.expectNoPageOverflow();
  await app.fit.breakForSelfTest("wide");
  await expect(app.expectNoPageOverflow()).rejects.toThrow(/content (width|height)|scroll/);
});

/** Shows two folders; the answer checks every width, then goes back to the layout the test started in. */
async function twoFolders(app: FdashApp): Promise<() => Promise<void>> {
  const start = app.viewportWidth();
  await app.open();
  await app.any.showTwoFolders(["/work/src", "src"], ["/work/dst", "dst"]);
  return async () => {
    await atEveryWidth(app, () => app.expectNoPageOverflow());
    await app.resizeTo(start);
  };
}

test("menus fit the window", async ({ page }) => {
  const app = new FdashApp(page);
  const sweep = await twoFolders(app);
  for (const menu of await app.any.menus("src")) {
    await menu.open();
    await app.menus.expectOpen(menu.title);
    await sweep();
    await app.press("Escape");
    await app.menus.expectClosed(menu.title);
  }
});

test("the copy or move and conflict dialogs fit the window", async ({ page }) => {
  const app = new FdashApp(page);
  const start = app.viewportWidth();
  const sweep = await twoFolders(app);
  // c.txt exists in dst: copying it there asks about the conflict (a finger's drop opens the drop menu first).
  await app.any.copyByDragToTab("c.txt", "dst", sweep);
  await expect(app.conflict.dialog).toBeVisible();
  await sweep();
  await atEveryWidth(app, async () => {
    await app.conflict.expectReadable();
    await app.dialogFrame.expectActionsPinned(app.conflict.dialog, ["Skip", "Keep both", "Overwrite"], false);
  });
  await app.resizeTo(start);
  await app.conflict.answer("Skip");
  await expect(app.conflict.dialog).toBeHidden();
});
