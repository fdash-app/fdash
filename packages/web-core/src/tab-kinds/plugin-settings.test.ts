import type { VfsPathDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { CommandRegistry } from "../commands/command-registry.ts";
import { TAB_MENU_COMMANDS, type TabMenuContext } from "../commands/tab-commands.ts";
import { fakeBrowseContext } from "../testing/index.ts";
import { createWorkspace, DEFAULT_TAB_DEFAULTS } from "../workspace/workspace-state.ts";
import { folderTab } from "./folder/folder-kind.ts";
import { withPage } from "./page/page-kind.ts";
import type { KindTab } from "./tab-kind.ts";
import { withViewer } from "./viewer/viewer-kind.ts";

const movies: VfsPathDto = { rootId: "media", segments: ["Movies"] };
const OPEN = "tab.pluginSettings";

const registry = new CommandRegistry<TabMenuContext>();
for (const command of TAB_MENU_COMMANDS) registry.register(command);

/** The context while the active tab shows `kind`; what is opened goes into `opened`. */
function showing(kind: KindTab, opened: string[] = [], settingsAvailable = true): TabMenuContext {
  const workspace = createWorkspace({ panels: ["left", "right"], tabs: ["l1", "r1"] });
  const [left, right] = workspace.panels;
  const tabs = left.tabs.map((tab) => ({ ...tab, ...kind }));
  return {
    ...fakeBrowseContext({ workspace: { ...workspace, panels: [{ ...left, tabs }, right] } }),
    setHome: () => undefined,
    homeFolder: null,
    copyPath: () => undefined,
    settingsAvailable,
    openPluginSettings: (pluginId) => void opened.push(pluginId),
  };
}

const common = { opener: null, state: null };
const viewer = withViewer({
  ...common,
  viewerId: "text-viewer.text",
  path: { ...movies, segments: ["a.txt"] },
});
const page = withPage({
  ...common,
  pageId: "organizer.main",
  title: "Organizer",
  folder: movies,
  files: null,
});

describe("the settings of the plugin that draws a tab", () => {
  it("are those of the plugin its viewer or its page belongs to", async () => {
    const opened: string[] = [];
    await registry.execute(OPEN, showing(viewer, opened));
    await registry.execute(OPEN, showing(page, opened));
    expect(opened).toEqual(["text-viewer", "organizer"]);
  });

  it("are not offered on a folder, nor while the settings cannot be loaded", () => {
    expect(registry.isEnabled(OPEN, showing(folderTab(movies, DEFAULT_TAB_DEFAULTS)))).toBe(false);
    expect(registry.isEnabled(OPEN, showing(page, [], false))).toBe(false);
  });
});
