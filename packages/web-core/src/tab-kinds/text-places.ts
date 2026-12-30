/** Where the user is in the texts of a described screen, whichever kind of tab it stands in. */
import type { VfsPathDto } from "@fdash-app/contracts";
import type { TabPlaceContext } from "../commands/tab-place.ts";
import { findTab } from "../workspace/workspace-state.ts";
import { pageData, withPage } from "./page/page-kind.ts";
import {
  type LeftText,
  lastLeftIn,
  leftIn,
  type TextPlace,
  type TextPlaceOf,
  withoutViews,
  withTextPlace,
} from "./stored-text-places.ts";
import type { KindTab } from "./tab-kind.ts";
import { viewerData, withViewer } from "./viewer/viewer-kind.ts";

/** Where a text belongs: to its file, and one of the plugin's own to the file that the viewer shows. */
export function textFileIn(tab: KindTab | undefined, path: VfsPathDto | null): VfsPathDto | null {
  return path ?? (tab === undefined ? undefined : viewerData(tab)?.path) ?? null;
}

const placesIn = (tab: KindTab | undefined): readonly TextPlace[] =>
  (tab === undefined ? undefined : (pageData(tab) ?? viewerData(tab)))?.texts ?? [];

/** How the text of an element was left in this tab. `path`: of {@link textFileIn}. */
export function textPlaceIn(tab: KindTab | undefined, of: TextPlaceOf): LeftText {
  return leftIn(placesIn(tab), of);
}

/** How the text of a file was left last in this tab, whichever element showed it. */
export function fileLeftIn(tab: KindTab | undefined, path: VfsPathDto): LeftText {
  return lastLeftIn(placesIn(tab), path);
}

/** What a tab that is duplicated gives its copy, which edits its texts in views of its own. */
export function duplicatedKind(tab: KindTab): KindTab {
  const [page, viewer] = [pageData(tab), viewerData(tab)];
  if (page?.texts !== undefined) return withPage({ ...page, texts: withoutViews(page.texts) });
  if (viewer?.texts !== undefined) return withViewer({ ...viewer, texts: withoutViews(viewer.texts) });
  return { kindId: tab.kindId, kindData: tab.kindData };
}

export function keepTextPlace(
  { workspace, dispatch }: Pick<TabPlaceContext, "workspace" | "dispatch">,
  tabId: string,
  of: TextPlaceOf,
  left: Partial<LeftText>,
): void {
  const tab = findTab(workspace, tabId);
  if (tab === undefined) return;
  const [page, viewer] = [pageData(tab), viewerData(tab)];
  const keep = (kind: KindTab) => dispatch({ type: "setTabKind", tabId, kind });
  if (page !== undefined) keep(withPage({ ...page, texts: withTextPlace(page.texts ?? [], of, left) }));
  if (viewer !== undefined)
    keep(withViewer({ ...viewer, texts: withTextPlace(viewer.texts ?? [], of, left) }));
}
