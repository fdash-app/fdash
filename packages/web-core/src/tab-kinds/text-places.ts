/** Where the user is in the texts of a described screen, whichever kind of tab it stands in. */
import type { VfsPathDto } from "@fdash-app/contracts";
import type { TabPlaceContext } from "../commands/tab-place.ts";
import { findTab } from "../workspace/workspace-state.ts";
import { pageData, withPage } from "./page/page-kind.ts";
import { byteIn, type TextPlace, withTextPlace } from "./stored-text-places.ts";
import type { KindTab } from "./tab-kind.ts";
import { viewerData, withViewer } from "./viewer/viewer-kind.ts";

/** Where a text belongs: to its file, and one of the plugin's own to the file that the viewer shows. */
export function textFileIn(tab: KindTab | undefined, path: VfsPathDto | null): VfsPathDto | null {
  return path ?? (tab === undefined ? undefined : viewerData(tab)?.path) ?? null;
}

/** The byte where the text of an element was left in this tab; 0 for one that was not there. `path`: of {@link textFileIn}. */
export function textPlaceIn(tab: KindTab | undefined, of: Pick<TextPlace, "element" | "path">): number {
  const data = tab === undefined ? undefined : (pageData(tab) ?? viewerData(tab));
  return byteIn(data?.texts ?? [], of);
}

export function keepTextPlace(
  { workspace, dispatch }: Pick<TabPlaceContext, "workspace" | "dispatch">,
  tabId: string,
  place: TextPlace,
): void {
  const tab = findTab(workspace, tabId);
  if (tab === undefined) return;
  const [page, viewer] = [pageData(tab), viewerData(tab)];
  const keep = (kind: KindTab) => dispatch({ type: "setTabKind", tabId, kind });
  if (page !== undefined) keep(withPage({ ...page, texts: withTextPlace(page.texts ?? [], place) }));
  if (viewer !== undefined) keep(withViewer({ ...viewer, texts: withTextPlace(viewer.texts ?? [], place) }));
}
