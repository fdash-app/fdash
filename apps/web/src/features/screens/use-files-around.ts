import { formatPathText } from "@fdash-app/contracts";
import { type OpenScreens, screenOpening, type TabState } from "@fdash-app/web-core";
import { useCallback, useEffect, useRef, useState } from "react";
import { type ListLooks, useNeighbours } from "../viewers/use-neighbours.ts";
import type { WorkspaceStore } from "../workspace/workspace-store.ts";

/**
 * Tells the screens of viewers which files are around theirs in the list the user sees: those that asked, at once and after every
 * change, as long as their tab is in sight. Answers what a screen asks with.
 */
export function useFilesAround(options: {
  readonly store: WorkspaceStore;
  readonly shown: readonly TabState[];
  readonly lists: ListLooks;
  readonly open: OpenScreens;
}): (tabId: string) => void {
  const { store, shown, lists, open } = options;
  /** How often each tab asked: a screen that was opened again knows nothing. */
  const [asked, setAsked] = useState<ReadonlyMap<string, number>>(new Map());
  const asking = shown.filter(({ id }) => asked.has(id));
  const { madeOf, around } = useNeighbours(store, asking, lists);
  const told = useRef(new Map<string, readonly unknown[]>());
  useEffect(() => {
    for (const tab of asking) {
      const path = screenOpening(tab).file?.path;
      const made = madeOf(tab.id);
      // Without the list there is nothing to say yet.
      if (path === undefined || made?.[0] === undefined) continue;
      const now = [asked.get(tab.id), formatPathText(path), ...made];
      const last = told.current.get(tab.id);
      if (last?.length === now.length && now.every((each, at) => each === last[at])) continue;
      told.current.set(tab.id, now);
      const files = around(tab.id, path) ?? { before: [], after: [] };
      open.clientOf(tab.id)?.tell({ type: "around", path, ...files });
    }
  });
  return useCallback(
    (tabId) => setAsked((before) => new Map(before).set(tabId, (before.get(tabId) ?? 0) + 1)),
    [],
  );
}
