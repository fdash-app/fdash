import type { DetachedTab, TabLuggage } from "@fdash-app/contracts";
import { activeTab, type PackFailure, type TabCarrier, tabForWindow, viewerData } from "@fdash-app/web-core";
import type { WorkspaceStore } from "../workspace/workspace-store.ts";

/**
 * The tab of this window with its luggage, for the app's window, or why it stays: also when the user chose another viewer meanwhile and
 * the luggage is that of the one before.
 */
export async function packTab(
  carrier: TabCarrier,
  store: Pick<WorkspaceStore, "getState">,
): Promise<{ readonly tab: DetachedTab; readonly luggage: TabLuggage } | PackFailure> {
  const before = activeTab(store.getState());
  const luggage = await carrier.pack(before.id);
  if (typeof luggage === "string") return luggage;
  const now = activeTab(store.getState());
  if (viewerData(now)?.viewerId === viewerData(before)?.viewerId) return { tab: tabForWindow(now), luggage };
  carrier.stay(before.id);
  return "busy";
}
