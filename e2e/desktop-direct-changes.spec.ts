import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { NOTES_PLUGIN } from "./fixtures/direct-plugin.ts";
import { shown } from "./fixtures/shown-path.ts";
import { expect, test } from "./fixtures/test.ts";
import { WORK_ROOT, workNames } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { PluginsPage } from "./pages/plugins-page.ts";

/** A plugin may change files without the preview (ADR-0061, 4), until the owner takes that back on its page. */
const FILE_MENU = "File actions";
const { name: PLUGIN, command: COMMAND, plan: PLAN } = NOTES_PLUGIN;

test("a plugin changes files at once while it may, and shows the change first when that was taken back", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const plugins = new PluginsPage(page);
  const writeNote = async () => {
    await app.left.click("idea.draft");
    await app.left.list.press("Shift+F10");
    await app.menus.choose(FILE_MENU, COMMAND);
  };
  const allow = async (allowed: boolean, rights: string) => {
    await app.openSettings();
    await app.settings.openPlugins();
    await plugins.setChangesDirectly(PLUGIN, allowed);
    await plugins.expectFacts(PLUGIN, { "Allowed to": rights });
    await app.settings.close();
  };
  writeFileSync(join(WORK_ROOT, "src", "idea.draft"), "an idea");
  await app.open();
  await app.left.goTo("/work/src");
  await app.left.expectFolder("src");
  const before = workNames("src");

  await writeNote();
  await expect.poll(() => workNames("src")).toEqual([...before, "note.txt"].sort());
  await app.jobs.open();
  await app.jobs.expectStatus(PLAN, "Done");
  await app.jobs.close();
  // What went well needs no card, and its undo is that of any job.
  await expect(app.jobs.card(PLAN)).toBeHidden();

  await allow(false, "Nothing");
  await writeNote();
  await app.plugins.expectOperations(PLAN, [shown("Write file /work/src/note.txt")]);
  await app.plugins.cancelPlan(PLAN);
  expect(workNames("src")).toEqual([...before, "note.txt"].sort());

  await allow(true, "Change your files without asking first");
  await writeNote();
  await expect.poll(() => workNames("src")).toHaveLength(before.length + 2);
});
