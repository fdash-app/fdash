import { activeTab, allTabs, folderData, type ShownWait, shownStep } from "@fdash-app/web-core";
import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { onStartedHere, useJobs } from "../jobs/use-jobs.ts";
import type { PanelView } from "../panel/use-panel-view.ts";
import type { WorkspaceStore } from "../workspace/workspace-store.ts";

/**
 * Puts the cursor on the entry a job made (`shows` of its plan), for the job started last here: web-core
 * `shownStep` decides.
 */
export function useShowAfterJob(store: WorkspaceStore, views: readonly [PanelView, PanelView]): void {
  const queryClient = useQueryClient();
  const { jobs } = useJobs();
  const [wait, setWait] = useState<ShownWait | null>(null);
  useEffect(
    () =>
      onStartedHere(queryClient, (job) => {
        const state = store.getState();
        const panel = state.activePanel;
        const tab = activeTab(state, panel);
        const folder = folderData(tab);
        if (folder === undefined) return;
        setWait({ jobId: job.id, panel, tabId: tab.id, cursor: folder.cursor });
      }),
    [queryClient, store],
  );
  useEffect(() => {
    if (wait === null) return;
    const state = store.getState();
    const tab = allTabs(state).find(({ id }) => id === wait.tabId);
    const folder = tab === undefined ? undefined : folderData(tab);
    const view = views[wait.panel];
    const isShown = activeTab(state, wait.panel).id === wait.tabId && view.status === "ready";
    const step = shownStep(
      wait,
      jobs.find((job) => job.id === wait.jobId),
      folder === undefined
        ? undefined
        : { location: folder.location, cursor: folder.cursor, rows: isShown ? view.rows : null },
    );
    if (step.kind === "show")
      store.dispatch({ type: "setCursor", name: step.name, tabId: wait.tabId, shows: true });
    if (step.kind !== "wait") setWait(null);
    else if (step.wait !== wait) setWait(step.wait);
  }, [wait, jobs, views, store]);
}
