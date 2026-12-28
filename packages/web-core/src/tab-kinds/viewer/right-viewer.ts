import type { TabState, WorkspaceState } from "../../workspace/workspace-state.ts";
import { findTab } from "../../workspace/workspace-state.ts";
import { isSureTab, viewerData } from "./viewer-kind.ts";

export interface WatchedWorkspace {
  readonly getState: () => WorkspaceState;
  readonly subscribe: (listener: () => void) => () => void;
}

/**
 * Whether the viewer a tab has now by the name of its file alone turns out to be the right one: `true` once it is known
 * to be, `false` when another one takes its place or the tab goes first. `isSameIn`: whether the tab still shows it.
 */
export function rightViewer(
  store: WatchedWorkspace,
  tab: TabState,
  isSameIn: (now: TabState) => boolean = (now) => viewerData(now)?.viewerId === viewerData(tab)?.viewerId,
): Promise<boolean> {
  return new Promise((resolve) => {
    let stop: () => void = () => undefined;
    const look = () => {
      const now = findTab(store.getState(), tab.id);
      const isSame = now !== undefined && isSameIn(now);
      if (isSame && !isSureTab(now)) return;
      stop();
      resolve(isSame);
    };
    stop = store.subscribe(look);
    look();
  });
}

/** Whether the viewers in tabs turn out to be right that were drawn before that was known. */
export class RightViewers {
  readonly #store: WatchedWorkspace;
  #known: ReadonlyMap<string, Promise<boolean>> = new Map();

  constructor(store: WatchedWorkspace) {
    this.#store = store;
  }

  /**
   * By the id of the tab, for those of `tabs` whose viewer goes by the name of the file; the same promise as long as it
   * does. What was known of any other tab is forgotten, so nothing stays of one that was closed before the answer.
   */
  of(tabs: readonly TabState[]): ReadonlyMap<string, Promise<boolean>> {
    const guesses = tabs.filter((tab) => !isSureTab(tab));
    this.#known = new Map(
      guesses.map((tab) => [tab.id, this.#known.get(tab.id) ?? rightViewer(this.#store, tab)]),
    );
    return this.#known;
  }
}
