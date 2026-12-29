import type { DetachedTab, TabLuggage } from "@fdash-app/contracts";
import { activeTab, type TabCarrier, tabForWindow, viewerData } from "@fdash-app/web-core";
import type { WorkspaceStore } from "../workspace/workspace-store.ts";

/**
 * The tab of this window with its luggage, for the app's window. `undefined`: it stays, as its plugin still has something to answer, or
 * the user chose another viewer meanwhile and the luggage is that of the one before.
 */
export async function packTab(
  carrier: TabCarrier,
  store: Pick<WorkspaceStore, "getState">,
): Promise<{ readonly tab: DetachedTab; readonly luggage: TabLuggage } | undefined> {
  const before = activeTab(store.getState());
  const luggage = await carrier.pack(before.id);
  if (luggage === undefined) return undefined;
  const now = activeTab(store.getState());
  if (viewerData(now)?.viewerId === viewerData(before)?.viewerId) return { tab: tabForWindow(now), luggage };
  carrier.stay(before.id);
  return undefined;
}
