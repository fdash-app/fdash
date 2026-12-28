/** What is done with the tabs of plugins' pages: open, hand files over, keep what the page saved. */
import type { VfsPathDto, ViewState } from "@fdash-app/contracts";
import type { TabPlaceContext } from "../../commands/tab-place.ts";
import { activeTab, findTab } from "../../workspace/workspace-state.ts";
import { type OpenBesideContext, openBeside } from "../open-beside.ts";
import type { KindTab } from "../tab-kind.ts";
import { type PageData, type PageFile, pageData, type TextPlace, withPage } from "./page-kind.ts";

export type OpenPageContext = Omit<OpenBesideContext, "layout"> & Partial<Pick<OpenBesideContext, "layout">>;

/**
 * Opens a page in a new tab, always a new one, as each has its own files, beside the active one
 * (`openBeside`). A panel that is full says so, opens nothing and the answer is false.
 */
export function openPage(context: OpenPageContext, page: Omit<PageData, "opener" | "state">): boolean {
  const opener = activeTab(context.workspace);
  const kind = withPage({ ...page, opener: opener.id, state: null });
  return openBeside({ ...context, layout: context.layout ?? "dual" }, opener, kind) !== undefined;
}

/** Keeps what the page `pageId` saved with its tab. From its first state on, the files are the page's matter. */
export function savePageState(
  { workspace, dispatch }: Pick<TabPlaceContext, "workspace" | "dispatch">,
  tabId: string,
  pageId: string,
  state: ViewState,
): void {
  const tab = findTab(workspace, tabId);
  const data = tab === undefined ? undefined : pageData(tab);
  if (data === undefined || data.pageId !== pageId) return;
  const kind = withPage({ ...data, state, files: state === null ? data.files : null });
  dispatch({ type: "setTabKind", tabId, kind });
}

const MOST_PLACES = 20;
const isSamePath = (one: VfsPathDto | null, other: VfsPathDto | null) =>
  JSON.stringify(one) === JSON.stringify(other);

/** The byte where a view of a text was left in this tab; 0 for one that was not there, or that shows another file now. */
export function textPlaceIn(tab: KindTab | undefined, view: number, path: VfsPathDto | null): number {
  const texts = (tab === undefined ? undefined : pageData(tab))?.texts ?? [];
  return texts.find((text) => text.view === view && isSamePath(text.path, path))?.byte ?? 0;
}

/** Keeps where the user is in a text of a described screen; the views left longest ago are forgotten. */
export function keepTextPlace(
  { workspace, dispatch }: Pick<TabPlaceContext, "workspace" | "dispatch">,
  tabId: string,
  place: TextPlace,
): void {
  const tab = findTab(workspace, tabId);
  const data = tab === undefined ? undefined : pageData(tab);
  if (data === undefined) return;
  const others = (data.texts ?? []).filter(({ view }) => view !== place.view);
  const texts = [...others, place].slice(-MOST_PLACES);
  dispatch({ type: "setTabKind", tabId, kind: withPage({ ...data, texts }) });
}

/**
 * Keeps files dropped on a page with those it was opened with, so it has them all when it is loaded again. A
 * page with a saved state gets the state then, so it saves the new ones itself.
 */
export function handFiles(
  { workspace, dispatch }: Pick<TabPlaceContext, "workspace" | "dispatch">,
  tabId: string,
  files: readonly PageFile[],
): void {
  const tab = findTab(workspace, tabId);
  const data = tab === undefined ? undefined : pageData(tab);
  if (data === undefined || data.state !== null) return;
  dispatch({
    type: "setTabKind",
    tabId,
    kind: withPage({ ...data, files: [...(data.files ?? []), ...files] }),
  });
}
