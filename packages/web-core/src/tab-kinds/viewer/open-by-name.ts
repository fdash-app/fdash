/**
 * Opening a file by its name while its content is still asked for (ADR-0034): the tab is there at once and its viewer
 * begins to read, but shows nothing of the file until the answer says that it is the right one (`ViewerData.byName`).
 */
import type { VfsPathDto } from "@fdash-app/contracts";
import { activeTab, allTabs, findTab, type WorkspaceState } from "../../workspace/workspace-state.ts";
import type { OpenBesideContext } from "../open-beside.ts";
import { isSureTab, type ViewerData, viewerData } from "./viewer-kind.ts";
import { openViewer, showsIn, switchViewer, viewerTabOf } from "./viewer-tabs.ts";

/** What the content of a file tells. */
export interface ToldByContent {
  /** The viewer its content tells, `undefined` for none. It never fails. */
  readonly told: Promise<string | undefined>;
  /** No viewer opens what the content is: the user is asked. */
  readonly ask: () => void;
}

type NamedFile = Pick<ViewerData, "viewerId" | "path" | "opener">;

export interface NamedOpening extends ToldByContent {
  /** The file with the viewer its name tells. */
  readonly file: NamedFile;
}

/** The tabs whose viewer goes by the name of the file, and what becomes of them. */
export class OpenedByName {
  readonly #context: () => OpenBesideContext;
  /** The content of their files is asked for. */
  readonly #asked = new Set<string>();

  /** `context` is asked each time: the workspace changes while the content is asked for. */
  constructor(context: () => OpenBesideContext) {
    this.#context = context;
  }

  open({ file, ...content }: NamedOpening): void {
    const context = this.#context();
    const id = context.newTabId();
    // Before the tab is there, so that nobody finds it left (`left`).
    this.#asked.add(id);
    const opened = openViewer({ ...context, newTabId: () => id }, { ...file, byName: true });
    if (opened?.tabId !== id) this.#asked.delete(id);
    if (opened !== undefined) this.#settle(opened.tabId, file, content);
  }

  /** The tabs nobody asks for, as those from before a reload of the page. */
  left(workspace: WorkspaceState): readonly string[] {
    const tabs = allTabs(workspace).filter((tab) => !isSureTab(tab) && !this.#asked.has(tab.id));
    return tabs.map((tab) => tab.id);
  }

  /** Asks for the content of the files in those tabs. */
  resume(askFor: (file: { readonly path: VfsPathDto; readonly opener: string }) => ToldByContent): void {
    const { workspace } = this.#context();
    for (const tabId of this.left(workspace)) {
      const tab = findTab(workspace, tabId);
      const data = tab === undefined ? undefined : viewerData(tab);
      if (data === undefined) continue;
      this.#asked.add(tabId);
      const { viewerId, path, opener } = data;
      this.#settle(tabId, { viewerId, path, opener }, askFor({ path, opener: opener ?? tabId }));
    }
  }

  #settle(tabId: string, file: NamedFile, { told, ask }: ToldByContent): void {
    const wasSure = this.#isSure(tabId);
    void told.then((viewerId) => {
      const context = this.#context();
      const tab = findTab(context.workspace, tabId);
      this.#asked.delete(tabId);
      // Not when the user closed the tab meanwhile or chose a viewer there.
      if (tab === undefined || !showsIn(tab, file) || isSureTab(tab) !== wasSure) return;
      if (viewerId === file.viewerId) switchViewer(context, tabId, viewerId);
      else if (!wasSure) this.#correct(tabId, file, viewerId, ask);
      else if (viewerId === undefined) ask();
      else this.#openBesideIt(tabId, { ...file, viewerId });
    });
  }

  /** The tab was open before and stays as it is. A user who left it meanwhile stays where they are. */
  #openBesideIt(tabId: string, file: NamedFile): void {
    const context = this.#context();
    if (activeTab(context.workspace).id === tabId) openViewer(context, file);
  }

  /** The tab shows the file in the right viewer, unless another tab does or there is none. */
  #correct(tabId: string, file: NamedFile, viewerId: string | undefined, ask: () => void): void {
    const context = this.#context();
    const isElsewhere = viewerId !== undefined && viewerTabOf(context.workspace, { ...file, viewerId });
    if (viewerId !== undefined && !isElsewhere) {
      switchViewer(context, tabId, viewerId);
      return;
    }
    const isActive = activeTab(context.workspace).id === tabId;
    context.dispatch({ type: "closeTab", tabId });
    // One that is locked or the last of its panel stays, and is not to wait for ever.
    if (findTab(this.#context().workspace, tabId) !== undefined)
      switchViewer(this.#context(), tabId, viewerId ?? file.viewerId);
    // A user who went on meanwhile stays where they are.
    if (viewerId === undefined) ask();
    else if (isActive) openViewer(this.#context(), { ...file, viewerId });
  }

  #isSure(tabId: string): boolean {
    const tab = findTab(this.#context().workspace, tabId);
    return tab === undefined || isSureTab(tab);
  }
}
