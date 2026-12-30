import type { BrowseContext } from "../../commands/browse-context.ts";
import type { Command } from "../../commands/command-registry.ts";
import type { TabViewerControls } from "../../commands/viewer-controls.ts";
import type { OpenerKind } from "../../plugins/viewers.ts";
import { activeTab } from "../../workspace/workspace-state.ts";
import { type ViewerData, viewedName, viewerData } from "./viewer-kind.ts";
import { leaveViewer } from "./viewer-tabs.ts";

/** What changing the viewer of a tab needs: a window with one tab has it too. */
export interface ViewerChoiceContext extends Pick<BrowseContext, "workspace"> {
  readonly viewers?: TabViewerControls;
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

/** Whether View, or Edit, has something to do on the active viewer's tab: go back from it, or take its place. */
export function canShowTab(context: ViewerChoiceContext, of: OpenerKind): boolean {
  const data = shown(context);
  const { viewers } = context;
  if (data === undefined || viewers === undefined) return false;
  return viewers.kindOf(data.viewerId) === of || viewers.count(fileOf(data), of) > 0;
}

/**
 * View, or Edit, on a viewer's tab: shown that way already, the file is left by `back`; else the other one takes its
 * place (ADR-0061, decision 6). `false`: the active tab is no viewer's.
 */
export function showTab(context: ViewerChoiceContext, of: OpenerKind, back: () => void): boolean {
  const data = shown(context);
  if (data === undefined) return false;
  const { viewers } = context;
  if (viewers?.kindOf(data.viewerId) === of) back();
  else viewers?.switchTo(fileOf(data), activeTab(context.workspace).id, of);
  return true;
}

/**
 * View and Edit of a window with one tab, which lists no files: the list is in the other window, so there is no going
 * back. Known there all the same, so the keys are not left to the browser (F3 searches there).
 */
export const DETACHED_VIEWER_COMMANDS: readonly Command<ViewerChoiceContext>[] = (
  [
    ["entry.view", "viewers", "viewFile"],
    ["entry.edit", "editors", "editFile"],
  ] as const
).map(([id, of, icon]) => ({
  id,
  titleKey: `commands.${id}`,
  icon,
  isOffered: (context) => of === "viewers" || context.viewers?.hasEditors === true,
  isEnabled: (context) => canShowTab(context, of),
  run: (context) => void showTab(context, of, () => undefined),
}));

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
    // Back to the list, the viewer stays open.
    id: "viewer.back",
    titleKey: "commands.viewer.back",
    icon: "back",
    isEnabled: (context) => shown(context) !== undefined,
    run: (context) => leaveViewer(context, "keep"),
  },
  VIEWER_SWITCH_COMMAND,
];
