/** The described screens in tabs (ADR-0050): one of a plugin's own, or the one a viewer shows its file in. */
import type { ScreenOpening, ViewState } from "@fdash-app/contracts";
import type { TabPlaceContext } from "../commands/tab-place.ts";
import type { ScreenOption, ViewerOption } from "../plugins/viewers.ts";
import type { TabState } from "../workspace/workspace-state.ts";
import { pageData, savePageState } from "./page/index.ts";
import type { KindTab } from "./tab-kind.ts";
import { saveViewState, viewerData } from "./viewer/index.ts";

/** What the plugins of this window offer. */
export interface OfferedScreens {
  readonly viewerOf: (viewerId: string) => ViewerOption | undefined;
  readonly screenOf: (pageId: string) => ScreenOption | undefined;
}

/** `undefined` for a tab without a screen, or whose plugin is not there. */
export function tabScreen(tab: KindTab, { viewerOf, screenOf }: OfferedScreens): ScreenOption | undefined {
  const viewer = viewerData(tab);
  if (viewer !== undefined) return viewerOf(viewer.viewerId)?.screen;
  const page = pageData(tab);
  return page === undefined ? undefined : screenOf(page.pageId);
}

/** What the screen in a tab is opened with: a page's files, a viewer's file, and what it saved. */
export function screenOpening(tab: KindTab | undefined): Omit<ScreenOpening, "locale"> {
  const viewer = tab === undefined ? undefined : viewerData(tab);
  const page = tab === undefined ? undefined : pageData(tab);
  const files = page?.files ?? null;
  const state = viewer?.state ?? page?.state ?? null;
  return {
    ...(viewer === undefined ? {} : { file: { path: viewer.path } }),
    ...(files === null ? {} : { files: [...files] }),
    ...(state === null ? {} : { state }),
  };
}

/** Keeps what its screen saved with the tab. */
export function saveScreenState(
  context: Pick<TabPlaceContext, "workspace" | "dispatch">,
  tab: TabState,
  state: ViewState,
): void {
  const viewer = viewerData(tab);
  if (viewer !== undefined) saveViewState(context, tab.id, { ...viewer, state });
  const page = pageData(tab);
  if (page !== undefined) savePageState(context, tab.id, page.pageId, state);
}
