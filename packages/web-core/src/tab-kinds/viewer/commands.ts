import type { BrowseContext } from "../../commands/browse-context.ts";
import type { Command } from "../../commands/command-registry.ts";
import type { ViewerControls } from "../../commands/viewer-controls.ts";
import { activeTab } from "../../workspace/workspace-state.ts";
import { type ViewerData, viewedName, viewerData } from "./viewer-kind.ts";
import { leaveViewer } from "./viewer-tabs.ts";

/** What changing the viewer of a tab needs: a window with one tab has it too. */
export interface ViewerChoiceContext extends Pick<BrowseContext, "workspace"> {
  readonly viewers?: Pick<ViewerControls, "chooseViewer">;
}

const shown = ({ workspace }: Pick<BrowseContext, "workspace">): ViewerData | undefined =>
  viewerData(activeTab(workspace));

const fileOf = (data: ViewerData) => ({ path: data.path, name: viewedName(data) });

/** Another viewer for the file, in the same tab. */
export const VIEWER_SWITCH_COMMAND: Command<ViewerChoiceContext> = {
  id: "viewer.switch",
  titleKey: "commands.viewer.switch",
  icon: "openWith",
  // Also when no other viewer opens the file: the question offers Download too (owner 2026-12-28).
  isEnabled: (context) => shown(context) !== undefined,
  run: (context) => {
    const data = shown(context);
    if (data !== undefined) context.viewers?.chooseViewer(fileOf(data), activeTab(context.workspace).id);
  },
};

/** The commands of the active tab when it is a viewer. */
export const VIEWER_TAB_COMMANDS: readonly Command<BrowseContext>[] = [
  {
    // Escape and Back. A locked viewer is left, not closed.
    id: "viewer.close",
    titleKey: "commands.viewer.close",
    icon: "dismiss",
    isEnabled: (context) => shown(context) !== undefined,
    run: (context) => leaveViewer(context, "close"),
  },
  {
    // The key of View (F3): back to the list, the viewer stays open.
    id: "viewer.back",
    titleKey: "commands.viewer.back",
    icon: "back",
    isEnabled: (context) => shown(context) !== undefined,
    run: (context) => leaveViewer(context, "keep"),
  },
  VIEWER_SWITCH_COMMAND,
];
