import type { OpenDialogs, OpenScreens, TabCarrier, TabJobs, UnsavedTabs } from "@fdash-app/web-core";
import { useMemo } from "react";
import type { FrameDesk } from "../frames/frame-desk.ts";
import { useListPlaces } from "../panel/list-places-context.tsx";

/** What a window keeps of a tab besides its data, for the move to another window. */
export function useTabCarrier({
  open,
  tabJobs,
  openDialogs,
  desk,
  unsaved,
}: {
  readonly open: OpenScreens;
  readonly tabJobs: TabJobs;
  readonly openDialogs: OpenDialogs;
  readonly desk: Pick<FrameDesk, "leaveField">;
  readonly unsaved: Pick<UnsavedTabs, "keep" | "isKept">;
}): TabCarrier {
  const places = useListPlaces();
  return useMemo(
    () => ({
      pack: async (tabId) => {
        const left = await open.handOver(tabId, {
          leaveFields: () => desk.leaveField(tabId),
          dialogs: openDialogs,
        });
        if (left === undefined) return "busy";
        if (!(await unsaved.keep(tabId))) {
          open.stay(tabId);
          return "unkept";
        }
        return { ...left, places: places?.ofTab(tabId) ?? [], jobs: [...tabJobs.handOver(tabId)] };
      },
      isFree: (tabId) => unsaved.isKept(tabId),
      stay: (tabId) => {
        open.stay(tabId);
        tabJobs.stay(tabId);
      },
      release: (tabId) => {
        open.release(tabId);
        tabJobs.release(tabId);
      },
      receive: (tabId, { places: carried, jobs, ...screen }) => {
        open.receive(tabId, screen);
        places?.receive(tabId, carried);
        tabJobs.receive(tabId, jobs);
      },
    }),
    [open, tabJobs, openDialogs, desk, places, unsaved],
  );
}
