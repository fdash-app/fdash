import type { BrowseContext } from "../commands/browse-context.ts";
import type { Command } from "../commands/command-registry.ts";
import { systemFile } from "../commands/system-open.ts";
import { viewedFile } from "../commands/viewer-controls.ts";
import { leadsToFile, type Row } from "../listing/listing-view.ts";
import { targetRows } from "../listing/target-rows.ts";
import { canShowTab, leaveViewer, showTab } from "../tab-kinds/index.ts";
import { activeFolder } from "../workspace/workspace-state.ts";
import type { OpenerKind } from "./viewers.ts";

/** View and "Open with…" run in the browse context, which carries the viewers (`ViewerControls`). */
export type ViewerCommandContext = BrowseContext;

/**
 * The one file the action is on (the marked row, else the cursor's; a context menu's scope) when
 * at least one viewer, or editor, opens it; none for several marked rows.
 */
function openable(context: ViewerCommandContext, ...kinds: readonly OpenerKind[]): Row | undefined {
  const rows = context.rowsOf(context.workspace.activePanel) ?? [];
  const folder = activeFolder(context.workspace);
  const targets = folder === undefined ? [] : targetRows(folder, rows, context.menuScope);
  const [row] = targets;
  if (targets.length !== 1 || row === undefined || !leadsToFile(row)) return undefined;
  const file = viewedFile(row);
  return kinds.some((of) => (context.viewers?.count(file, of) ?? 0) > 0) ? row : undefined;
}

/** View (F3) and Edit (F4): the file of the list, or that of the viewer's tab, with its default one. */
function opens(id: string, of: OpenerKind, icon: "viewFile" | "editFile"): Command<ViewerCommandContext> {
  return {
    id,
    titleKey: `commands.${id}`,
    icon,
    isEnabled: (context) => canShowTab(context, of) || openable(context, of) !== undefined,
    run: (context) => {
      if (showTab(context, of, () => leaveViewer(context, "keep"))) return;
      const row = openable(context, of);
      if (row !== undefined) context.viewers?.view(viewedFile(row), of);
    },
  };
}

/**
 * View, Edit and "Open with…" (owner decision 2026-12-21, ADR-0061): the file in its default viewer or editor, or the
 * choice of every one that opens it. They apply only to one file something opens ("Open with…" also to one the
 * system can open, ADR-0062); Edit is there only while an editor is.
 */
export const VIEWER_COMMANDS: readonly Command<ViewerCommandContext>[] = [
  opens("entry.view", "viewers", "viewFile"),
  {
    ...opens("entry.edit", "editors", "editFile"),
    isOffered: (context) => context.viewers?.hasEditors === true,
  },
  {
    id: "entry.openWith",
    titleKey: "commands.entry.openWith",
    icon: "openWith",
    isEnabled: (context) => (openable(context, "viewers", "editors") ?? systemFile(context)) !== undefined,
    run: (context) => {
      const row = openable(context, "viewers", "editors") ?? systemFile(context);
      if (row !== undefined) context.viewers?.chooseViewer(viewedFile(row));
    },
  },
];
