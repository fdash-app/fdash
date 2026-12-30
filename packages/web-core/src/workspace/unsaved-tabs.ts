/**
 * Closing tabs with changes that are not saved (ADR-0061, decision 1). Whatever makes a tab go, a command, a key, a tab set or the
 * window it is in, goes through {@link UnsavedTabs}, which asks first; nothing that closes tabs has to know of it. The question
 * is about what the user wants: the changes are kept until they say otherwise.
 */
import { workspaceReducer } from "./workspace.ts";
import {
  allTabs,
  findTab,
  type TabState,
  type WorkspaceAction,
  type WorkspaceDispatch,
  type WorkspaceState,
} from "./workspace-state.ts";

/**
 * What can be done with the changes of one tab, each answering whether it was done: after `save` and `discard` the tab has none that are
 * not saved, after `keep` they are all where they outlive it.
 */
export interface UnsavedChanges {
  readonly save: () => Promise<boolean>;
  readonly keep: () => Promise<boolean>;
  readonly discard: () => Promise<boolean>;
  /** Whether `keep` has nothing to do now. */
  readonly isKept: () => boolean;
}

/** `keep`: the tab closes, and the changes are there when its file is opened again. */
export type UnsavedAnswer = "save" | "keep" | "discard";

export interface UnsavedQuestion {
  /** The tabs that would close, at least one. */
  readonly tabs: readonly TabState[];
  /** The answer is being carried out. */
  readonly isBusy: boolean;
  /** `null`: nothing closes. */
  readonly answer: (answer: UnsavedAnswer | null) => void;
}

export interface UnsavedTabsDeps {
  readonly state: () => WorkspaceState;
  /** Changes the workspace without asking. */
  readonly apply: (action: WorkspaceAction) => void;
}

export class UnsavedTabs {
  readonly #deps: UnsavedTabsDeps;
  readonly #changes = new Map<string, UnsavedChanges>();
  readonly #listeners = new Set<() => void>();
  #question: UnsavedQuestion | null = null;

  constructor(deps: UnsavedTabsDeps) {
    this.#deps = deps;
  }

  /** Whoever edits in a tab says what can be done with its changes, `null` when there are none. The tab shows it. */
  tell(tabId: string, changes: UnsavedChanges | null): void {
    if (changes === null) this.#changes.delete(tabId);
    else this.#changes.set(tabId, changes);
    this.#deps.apply({ type: "setUnsaved", tabId, unsaved: changes !== null });
  }

  /** Changes the workspace, after asking when a tab with unsaved changes would be gone. */
  readonly dispatch: WorkspaceDispatch = (action, applied) => {
    this.#close(
      () => this.#lostBy(action),
      () => {
        this.#deps.apply(action);
        applied?.();
      },
    );
  };

  /** Closes the window with all its tabs, after asking. */
  closeWindow(close: () => void): void {
    this.#close(() => allTabs(this.#deps.state()).filter((tab) => this.#changes.has(tab.id)), close);
  }

  /** Before a tab goes to another window, which takes up what is kept: `false` when something is only here, and the tab has to stay. */
  async keep(tabId: string): Promise<boolean> {
    return (await this.#changes.get(tabId)?.keep()) ?? true;
  }

  /** The same at this moment. */
  isKept(tabId: string): boolean {
    return this.#changes.get(tabId)?.isKept() ?? true;
  }

  readonly question = (): UnsavedQuestion | null => this.#question;

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  /** A tab that goes to a window of its own is not lost. One that comes from there was closed with its window. */
  #lostBy(action: WorkspaceAction): readonly TabState[] {
    if (this.#changes.size === 0) return [];
    const state = this.#deps.state();
    const next = workspaceReducer(state, action);
    const isThere = (id: string) =>
      findTab(next, id) !== undefined || next.detached.some(({ tab }) => tab.id === id);
    return allTabs(state).filter((tab) => this.#changes.has(tab.id) && !isThere(tab.id));
  }

  #close(leaving: () => readonly TabState[], go: () => void): void {
    const tabs = leaving();
    if (tabs.length === 0) {
      go();
      this.#forgetGone();
      return;
    }
    // One question at a time: what is asked for behind a dialog does not happen, so no tab is lost.
    if (this.#question !== null) return;
    this.#ask({
      tabs,
      isBusy: false,
      answer: (answer) => void this.#answered({ tabs, leaving, go }, answer),
    });
  }

  async #answered(
    asked: {
      readonly tabs: readonly TabState[];
      readonly leaving: () => readonly TabState[];
      readonly go: () => void;
    },
    answer: UnsavedAnswer | null,
  ): Promise<void> {
    if (this.#question === null || this.#question.isBusy) return;
    if (answer === null) {
      this.#ask(null);
      return;
    }
    this.#ask({ ...this.#question, isBusy: true });
    let areDone: readonly boolean[] = [false];
    try {
      areDone = await Promise.all(
        asked.tabs.map(async ({ id }) => (await this.#changes.get(id)?.[answer]()) ?? true),
      );
    } finally {
      this.#ask(null);
    }
    // What could not be done is said by the tab, which stays.
    if (!areDone.every(Boolean)) return;
    if (answer === "keep") {
      asked.go();
      this.#forgetGone();
    } // Asked again when something was typed meanwhile.
    else this.#close(asked.leaving, asked.go);
  }

  #ask(question: UnsavedQuestion | null): void {
    this.#question = question;
    for (const listener of this.#listeners) listener();
  }

  #forgetGone(): void {
    if (this.#changes.size === 0) return;
    const state = this.#deps.state();
    for (const id of this.#changes.keys()) if (findTab(state, id) === undefined) this.#changes.delete(id);
  }
}
