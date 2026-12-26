import type { VfsPathDto, ViewState } from "@fdash-app/contracts";
import {
  type BrowseContext,
  type Command,
  type CommandRegistry,
  saveViewState,
  type ViewerOption,
  workspaceReducer,
} from "@fdash-app/web-core";
import { createContext, useContext } from "react";
import type { WorkspaceStore } from "../workspace/workspace-store.ts";

/** How a command's button looks. */
export type ButtonCommand = Pick<Command<never>, "title" | "titleKey" | "icon">;

/** What the views of viewers' tabs need of the shell. */
export interface ViewersView {
  /** The installed plugins are known; before that a viewer that is not found may still be there. */
  readonly loaded: boolean;
  readonly viewerOf: (viewerId: string) => ViewerOption | undefined;
  /** A page of a plugin's own, for the tab that shows it. */
  readonly pageOf: (pageId: string) => ViewerOption | undefined;
  /** Makes the tab the active one and runs a command, which then acts on it. */
  readonly run: (tabId: string, commandId: string) => void;
  /** The command, for its button, when it could run on the tab, were it the active one. */
  readonly commandOn: (tabId: string, commandId: string) => ButtonCommand | undefined;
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
    readonly viewers: Pick<ViewersView, "viewerOf" | "pageOf">;
  },
  onTab: Pick<ViewersView, "run" | "commandOn" | "keepPlace">,
): ViewersView {
  const { viewerOf, pageOf } = shell.viewers;
  return { ...onTab, loaded: shell.plugins.loaded, viewerOf, pageOf };
}

/** Commands for a tab that may not be the active one: the other panel shows a viewer too. */
export function commandsOnTab<Context extends BrowseContext>(options: {
  readonly store: WorkspaceStore;
  readonly registry: CommandRegistry<Context>;
  readonly context: () => Context;
  readonly run: (commandId: string) => void;
}): Pick<ViewersView, "run" | "commandOn" | "keepPlace"> {
  const { store, registry, context, run } = options;
  return {
    run: (tabId, commandId) => {
      store.dispatch({ type: "activateTab", tabId });
      run(commandId);
    },
    commandOn: (tabId, commandId) => {
      const now = context();
      const workspace = workspaceReducer(now.workspace, { type: "activateTab", tabId });
      return registry.isEnabled(commandId, { ...now, workspace }) ? registry.get(commandId) : undefined;
    },
    keepPlace: (tabId, viewerId, path, state) =>
      saveViewState({ workspace: store.getState(), dispatch: store.dispatch }, tabId, {
        viewerId,
        path,
        state,
      }),
  };
}
