import type { VfsPathDto } from "@fdash-app/contracts";
import { findTab, sameLocation, type TabState, type WorkspaceState } from "../workspace/workspace-state.ts";
import { folderData, type TabDefaults } from "./folder/index.ts";
import { viewerData } from "./viewer/index.ts";

/** The list whose files a viewer steps through. */
export interface SteppedList extends Pick<TabDefaults, "sort" | "showHidden"> {
  readonly folder: VfsPathDto;
  /** The tab that shows it, which may be narrowed; `null` when none does. */
  readonly tab: TabState | null;
}

/**
 * The list a viewer was opened from, as its tab shows it now. When that tab is gone, shows another folder or never
 * was, the folder as a new tab would show it. `undefined` when the tab `tabId` is no viewer.
 */
export function steppedList(
  workspace: WorkspaceState,
  tabId: string,
  defaults: TabDefaults,
): SteppedList | undefined {
  const viewer = findTab(workspace, tabId);
  const data = viewer === undefined ? undefined : viewerData(viewer);
  if (data === undefined) return undefined;
  const folder = { ...data.path, segments: data.path.segments.slice(0, -1) };
  const tab = data.opener === null ? undefined : findTab(workspace, data.opener);
  const shown = tab === undefined ? undefined : folderData(tab);
  if (tab === undefined || shown === undefined || !sameLocation(shown.location, folder)) {
    return { folder, sort: defaults.sort, showHidden: defaults.showHidden, tab: null };
  }
  return { folder, sort: shown.sort, showHidden: shown.showHidden, tab };
}
