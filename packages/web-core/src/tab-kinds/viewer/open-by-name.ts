/**
 * Opening a file by its name while its content is still asked for (ADR-0034): the tab is there at once and its viewer
 * begins to read, but shows nothing of the file until the answer says that it is the right one.
 */
import { findTab } from "../../workspace/workspace-state.ts";
import type { OpenBesideContext } from "../open-beside.ts";
import type { ViewerData } from "./viewer-kind.ts";
import { openViewer, showsIn, switchViewer, viewerTabOf } from "./viewer-tabs.ts";

export interface NamedOpening {
  /** The file with the viewer its name tells. */
  readonly file: Omit<ViewerData, "state">;
  /** The viewer its content tells, `undefined` for none. It never fails. */
  readonly told: Promise<string | undefined>;
  /** No viewer opens what the content is: the user is asked. */
  readonly ask: () => void;
}

/** The tabs whose viewer goes by the name of the file so far. */
export class OpenedByName {
  readonly #context: () => OpenBesideContext;
  readonly #listeners = new Set<() => void>();
  #unsure: ReadonlySet<string> = new Set();

  /** `context` is asked each time: the workspace changes while the content is asked for. */
  constructor(context: () => OpenBesideContext) {
    this.#context = context;
  }

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  /** The ids of these tabs; another set after each change. */
  readonly unsure = (): ReadonlySet<string> => this.#unsure;

  open({ file, told, ask }: NamedOpening): void {
    const context = this.#context();
    const id = context.newTabId();
    // Before the tab is there, so that it is never drawn without.
    this.#change((unsure) => unsure.add(id));
    const opened = openViewer({ ...context, newTabId: () => id }, file);
    if (opened?.isNew !== true) this.#change((unsure) => unsure.delete(id));
    if (opened === undefined) return;
    const { tabId, isNew } = opened;
    void told.then((viewerId) => {
      // Not when the user closed the tab meanwhile or chose another viewer there.
      if (viewerId !== file.viewerId && this.#shows(tabId, file)) {
        if (viewerId !== undefined) this.#correct(tabId, isNew, { ...file, viewerId });
        else {
          if (isNew) this.#context().dispatch({ type: "closeTab", tabId });
          ask();
        }
      }
      if (isNew) this.#change((unsure) => unsure.delete(tabId));
    });
  }

  /** The tab that was made shows the file in the right viewer, unless another tab does. */
  #correct(tabId: string, isNew: boolean, file: Omit<ViewerData, "state">): void {
    const context = this.#context();
    if (isNew && viewerTabOf(context.workspace, file) === undefined) {
      switchViewer(context, tabId, file.viewerId);
      return;
    }
    if (isNew) context.dispatch({ type: "closeTab", tabId });
    openViewer(this.#context(), file);
  }

  #shows(tabId: string, file: Omit<ViewerData, "state">): boolean {
    const tab = findTab(this.#context().workspace, tabId);
    return tab !== undefined && showsIn(tab, file);
  }

  #change(act: (unsure: Set<string>) => void): void {
    const unsure = new Set(this.#unsure);
    act(unsure);
    this.#unsure = unsure;
    for (const listener of this.#listeners) listener();
  }
}
