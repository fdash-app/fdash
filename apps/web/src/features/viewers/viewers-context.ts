import type { VfsPathDto, ViewState } from "@fdash-app/contracts";
import {
  type BrowseContext,
  type Command,
  type CommandRegistry,
  findTab,
  saveViewState,
  type ViewerOption,
  workspaceReducer,
} from "@fdash-app/web-core";
import { createContext, useContext } from "react";
import type { Formatters } from "../panel/format.ts";
import type { WorkspaceStore } from "../workspace/workspace-store.ts";

/** How a command's button looks. */
export type ButtonCommand = Pick<Command<never>, "title" | "titleKey" | "icon">;

/** What the views of viewers' tabs need of the shell. */
export interface ViewersView {
  /** The installed plugins are known; before that a viewer that is not found may still be there. */
  readonly loaded: boolean;
  readonly viewerOf: (viewerId: string) => ViewerOption | undefined;
  /** Whether the viewer of a tab is known to be right for its file; until then nothing of the file is shown. */
  readonly isSure: (tabId: string) => boolean;
  /** A page of a plugin's own, for the tab that shows it. */
  readonly pageOf: (pageId: string) => ViewerOption | undefined;
  /** Makes the tab the active one and runs a command, which then acts on it. */
  readonly run: (tabId: string, commandId: string) => void;
  /** The command, for its button, when it could run on the tab, were it the active one. */
  readonly commandOn: (tabId: string, commandId: string) => ButtonCommand | undefined;
  /** How numbers and sizes are written. */
  readonly formats: Pick<Formatters, "size" | "count">;
  /** Whether a tab is still open; `onTabs` tells of every change. */
  readonly hasTab: (tabId: string) => boolean;
  readonly onTabs: (listener: () => void) => () => void;
  /** Keeps where the user is in a file that fdash shows itself. */
  readonly keepPlace: (tabId: string, viewerId: string, path: VfsPathDto, state: ViewState) => void;
}

const ViewersContext = createContext<ViewersView | null>(null);

export const ViewersProvider = ViewersContext.Provider;

export function useViewersView(): ViewersView {
  const view = useContext(ViewersContext);
  if (view === null) throw new Error("useViewersView must be used inside ViewersProvider");
  return view;
}

/** The view for the shell's plugins and viewers, with the commands of `commandsOnTab`. */
export function viewersViewOf(
  shell: {
    readonly plugins: Pick<ViewersView, "loaded">;
    readonly viewers: Pick<ViewersView, "viewerOf" | "pageOf" | "isSure">;
  },
  onTab: Omit<ViewersView, "loaded" | "viewerOf" | "pageOf" | "isSure" | "formats">,
  formats: ViewersView["formats"],
): ViewersView {
  const { viewerOf, pageOf, isSure } = shell.viewers;
  return { ...onTab, loaded: shell.plugins.loaded, viewerOf, pageOf, isSure, formats };
}

/** What a tab keeps and whether it is there. */
export function tabsOf(store: WorkspaceStore): Pick<ViewersView, "keepPlace" | "hasTab" | "onTabs"> {
  return {
    hasTab: (tabId) => findTab(store.getState(), tabId) !== undefined,
    onTabs: store.subscribe,
    keepPlace: (tabId, viewerId, path, state) =>
      saveViewState({ workspace: store.getState(), dispatch: store.dispatch }, tabId, {
        viewerId,
        path,
        state,
      }),
  };
}

/** Commands for a tab that may not be the active one: the other panel shows a viewer too. */
export function commandsOnTab<Context extends BrowseContext>(options: {
  readonly store: WorkspaceStore;
  readonly registry: CommandRegistry<Context>;
  readonly context: () => Context;
  readonly run: (commandId: string) => void;
}): Pick<ViewersView, "run" | "commandOn"> & ReturnType<typeof tabsOf> {
  const { store, registry, context, run } = options;
  return {
    ...tabsOf(store),
    run: (tabId, commandId) => {
      store.dispatch({ type: "activateTab", tabId });
      run(commandId);
    },
    commandOn: (tabId, commandId) => {
      const now = context();
      const workspace = workspaceReducer(now.workspace, { type: "activateTab", tabId });
      return registry.isEnabled(commandId, { ...now, workspace }) ? registry.get(commandId) : undefined;
    },
  };
}
