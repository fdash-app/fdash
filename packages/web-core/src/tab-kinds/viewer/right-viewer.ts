import type { TabState, WorkspaceState } from "../../workspace/workspace-state.ts";
import { findTab } from "../../workspace/workspace-state.ts";
import { isSureTab, viewerData } from "./viewer-kind.ts";

export interface WatchedWorkspace {
  readonly getState: () => WorkspaceState;
  readonly subscribe: (listener: () => void) => () => void;
}

/**
 * Whether the viewer a tab has now by the name of its file alone turns out to be the right one: `true` once it is known
 * to be, `false` when another one takes its place or the tab goes first.
 */
export function rightViewer(store: WatchedWorkspace, tab: TabState): Promise<boolean> {
  const viewerId = viewerData(tab)?.viewerId;
  return new Promise((resolve) => {
    let stop: () => void = () => undefined;
    const look = () => {
      const now = findTab(store.getState(), tab.id);
      const isSame = now !== undefined && viewerData(now)?.viewerId === viewerId;
      if (isSame && !isSureTab(now)) return;
      stop();
      resolve(isSame);
    };
    stop = store.subscribe(look);
    look();
  });
}
