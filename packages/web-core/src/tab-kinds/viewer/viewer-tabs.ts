/** What is done with viewers' tabs: open, leave, show another file, another viewer. */
import { formatPathText, type VfsPathDto } from "@fdash-app/contracts";
import type { TabPlaceContext } from "../../commands/tab-place.ts";
import { leadsToFile, type Row } from "../../listing/listing-view.ts";
import {
  activeTab,
  allTabs,
  findTab,
  type TabState,
  type WorkspaceState,
} from "../../workspace/workspace-state.ts";
import { closeOrGoBack, goBack, type LeaveContext } from "../go-back.ts";
import { type OpenBesideContext, openBeside } from "../open-beside.ts";
import { handedOn } from "../stored-text-places.ts";
import { type ViewerData, viewerData, withViewer } from "./viewer-kind.ts";

type ViewerTabContext = Pick<TabPlaceContext, "workspace" | "dispatch">;

export interface ShownFileContext extends ViewerTabContext {
  /** The rows a tab listed when it was last shown; `undefined` when it was not shown yet. */
  readonly rowsOfTab: (tabId: string) => readonly Row[] | undefined;
}

/** Whether a tab shows this file in this viewer. */
export function showsIn(tab: TabState, file: Pick<ViewerData, "viewerId" | "path">): boolean {
  const shown = viewerData(tab);
  return shown?.viewerId === file.viewerId && formatPathText(shown.path) === formatPathText(file.path);
}

export function viewerTabOf(
  workspace: WorkspaceState,
  file: Pick<ViewerData, "viewerId" | "path">,
): TabState | undefined {
  return allTabs(workspace).find((tab) => showsIn(tab, file));
}

/**
 * Shows a file in a viewer: the tab that has it already, wherever it is (plan 3.4), else a new tab
 * beside the one it was opened from (3.1, `openBeside`), or beside the active one when that is gone. A
 * file that is open already keeps its place. Answers which tab shows it, `undefined` when there was no room.
 */
export function openViewer(
  context: OpenBesideContext,
  file: Omit<ViewerData, "state">,
): { readonly tabId: string; readonly isNew: boolean } | undefined {
  const { workspace, dispatch } = context;
  const open = viewerTabOf(workspace, file);
  if (open !== undefined) {
    const data = viewerData(open);
    if (data !== undefined && file.opener !== open.id) {
      const kind = withViewer({ ...data, opener: file.opener });
      dispatch({ type: "setTabKind", tabId: open.id, kind });
    }
    dispatch({ type: "activateTab", tabId: open.id });
    return { tabId: open.id, isNew: false };
  }
  const from = (file.opener === null ? undefined : findTab(workspace, file.opener)) ?? activeTab(workspace);
  const tabId = openBeside(context, from, withViewer({ ...file, state: null }));
  return tabId === undefined ? undefined : { tabId, isNew: true };
}

/**
 * Leaves the active viewer for the tab it was opened from, else its neighbour, else a new tab on
 * the home folder. `close` closes it too, unless it is locked.
 */
export function leaveViewer(context: LeaveContext, how: "close" | "keep"): void {
  if (viewerData(activeTab(context.workspace)) === undefined) return;
  if (how === "close") closeOrGoBack(context);
  else goBack(context);
}

/**
 * The page of a viewer shows another file of its folder now (OQ-12, frame call `viewer.showing`,
 * checked by `FrameHost`): the tab is named after it, and the cursor of the tab it was opened from
 * moves to it when that tab lists it, so leaving the viewer ends on the last file shown. A file the
 * tab does not list (hidden, filtered out, another folder) leaves the cursor where it is.
 */
export function followShownFile(
  { workspace, dispatch, rowsOfTab }: ShownFileContext,
  tabId: string,
  path: VfsPathDto,
): void {
  const tab = findTab(workspace, tabId);
  const data = tab === undefined ? undefined : viewerData(tab);
  if (data === undefined) return;
  const state = formatPathText(data.path) === formatPathText(path) ? data.state : null;
  dispatch({ type: "setTabKind", tabId, kind: withViewer({ ...data, path, state }) });
  const { opener } = data;
  if (opener === null) return;
  const text = formatPathText(path);
  const row = rowsOfTab(opener)?.find((each) => leadsToFile(each) && formatPathText(each.path) === text);
  if (row !== undefined) dispatch({ type: "setCursor", name: row.name, tabId: opener });
}

/**
 * Shows the tab's file in another viewer or editor, in the same tab (plan 3.5). Chosen by the user or by the content of
 * the file, it is the right one from then on, also when it is the one that was there. `isSameScreen`: both show it in the
 * same described screen, which goes on with what it saved; another one takes up where the texts of the file were left.
 */
export function switchViewer(
  { workspace, dispatch }: ViewerTabContext,
  tabId: string,
  viewerId: string,
  isSameScreen = false,
): void {
  const tab = findTab(workspace, tabId);
  const data = tab === undefined ? undefined : viewerData(tab);
  if (data === undefined) return;
  const { byName, texts, ...sure } = data;
  const isSame = data.viewerId === viewerId;
  if (isSame && byName === undefined) return;
  const goesOn = isSame || isSameScreen;
  const state = goesOn ? data.state : null;
  const kept = goesOn ? texts : handedOn(texts ?? [], data.path);
  const places = kept === undefined || kept.length === 0 ? {} : { texts: kept };
  dispatch({ type: "setTabKind", tabId, kind: withViewer({ ...sure, ...places, viewerId, state }) });
}

/**
 * The page of `viewerId` says where the user is in `path` (frame call `state.save`): kept with the tab,
 * unless the tab shows another viewer or file by now, whose state this is not.
 */
export function saveViewState(
  { workspace, dispatch }: ViewerTabContext,
  tabId: string,
  { viewerId, path, state }: Pick<ViewerData, "viewerId" | "path" | "state">,
): void {
  const tab = findTab(workspace, tabId);
  const data = tab === undefined ? undefined : viewerData(tab);
  if (data === undefined || data.viewerId !== viewerId) return;
  if (formatPathText(data.path) !== formatPathText(path)) return;
  dispatch({ type: "setTabKind", tabId, kind: withViewer({ ...data, state }) });
}
