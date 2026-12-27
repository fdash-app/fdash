import type { Page } from "@playwright/test";
import { test } from "./fixtures/test.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { LONG, LongPlugins } from "./pages/plugin-repositories-long.ts";
import { PluginRepositoriesPage } from "./pages/plugin-repositories-page.ts";
import { enlargeText, expectNothingWider } from "./pages/widths.ts";

/**
 * The plugins of the settings on phones of every width (owner 2026-12-26: "Available" had a horizontal scrollbar),
 * with names, versions, links and reasons longer than the screen: nothing is wider than the window it stands in.
 */
const WIDTHS = [320, 360, 393, 412];

async function openPlugins(page: Page) {
  const app = new FdashApp(page);
  const repositories = new PluginRepositoriesPage(page, app);
  const long = new LongPlugins(page);
  await long.answer();
  await app.openSingle();
  await repositories.open();
  const { plugins } = repositories;
  /** `shown` fits at every width, with text of the usual size and with larger text. */
  const expectFits = async (what: string, shown = app.settings.dialog) => {
    for (const percent of [100, 130]) {
      await enlargeText(page, percent);
      for (const width of WIDTHS) {
        await app.resizeTo(width);
        await expectNothingWider(shown, `${what}, ${width} px wide, text ${percent} %`);
      }
    }
    await enlargeText(page, 100);
  };
  return { repositories, plugins, long, expectFits };
}

test("the available plugins with their versions and a failed download fit", async ({ page }) => {
  const { repositories, long, expectFits } = await openPlugins(page);
  await repositories.showTab("Available");
  await repositories.expectText(LONG.offered);
  await expectFits("available plugins");
  await repositories.openVersions(LONG.offered);
  await repositories.expectDescription(LONG.offered, LONG.description);
  await repositories.showPrereleases(LONG.offered);
  await long.failDownloads();
  await repositories.chooseVersion(LONG.offered, LONG.update);
  await repositories.expectText("The download failed.");
  await expectFits("versions");
});

test("the installed plugins and the page of one fit", async ({ page }) => {
  const { repositories, plugins, expectFits } = await openPlugins(page);
  await expectFits("installed plugins");
  await plugins.openSettings(LONG.broken);
  await expectFits("plugin that cannot run", plugins.settingsOf(LONG.broken));
  await plugins.leaveSettings(LONG.broken);
  await plugins.openSettings(LONG.installed);
  await repositories.openOtherVersions(LONG.installed);
  await expectFits("plugin page", plugins.settingsOf(LONG.installed));
});

test("the confirmation of an update and the question before a removal fit", async ({ page }) => {
  const { repositories, plugins, expectFits } = await openPlugins(page);
  await repositories.download(LONG.installed, `Update to ${LONG.update}…`);
  const title = `Update ${LONG.installed} from ${LONG.version} to ${LONG.update}?`;
  await expectFits("confirmation", repositories.confirmation(title));
  await repositories.decline(title);
  await plugins.openSettings(LONG.installed);
  await expectFits("removal", await plugins.askRemoval(LONG.installed));
});
