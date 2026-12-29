import type { VfsPathDto } from "@fdash-app/contracts";
import type { FrameMenu } from "@fdash-app/ui-kit";
import {
  type BrowseContext,
  type Command,
  type CommandRegistry,
  fileLeftIn,
  findTab,
  keepTextPlace,
  type LeftText,
  type PageOption,
  textFileIn,
  textPlaceIn,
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
  /** A page of a plugin's own, for the tab that shows it. */
  readonly pageOf: (pageId: string) => PageOption | undefined;
  /** Makes the tab the active one and runs a command, which then acts on it. */
  readonly run: (tabId: string, commandId: string) => void;
  /** The command, for its button, when it could run on the tab, were it the active one. */
  readonly commandOn: (tabId: string, commandId: string) => ButtonCommand | undefined;
  /** The menu of the tab for its header, in a window that has no strip to open it from. */
  readonly menu?: FrameMenu;
  /** How numbers and sizes are written. */
  readonly formats: Pick<Formatters, "size" | "count">;
  /** Whether a tab is still open; `onTabs` tells of every change. */
  readonly hasTab: (tabId: string) => boolean;
  readonly onTabs: (listener: () => void) => () => void;
  /**
   * How the text of an element in a described screen was left, and keeping it. `path`: `null` for one of the plugin's own, which
   * belongs to the file that a viewer shows; the answer has that one.
   */
  readonly textPlace: (
    tabId: string,
    element: string,
    path: VfsPathDto | null,
  ) => LeftText & { readonly path: VfsPathDto | null; readonly keep: (left: Partial<LeftText>) => void };
  /** How the text of this file was left last, before it is known which element shows it. */
  readonly fileLeft: (tabId: string, path: VfsPathDto) => LeftText;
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
  onTab: Omit<ViewersView, "loaded" | "viewerOf" | "pageOf" | "formats">,
  formats: ViewersView["formats"],
): ViewersView {
  const { viewerOf, pageOf } = shell.viewers;
  return { ...onTab, loaded: shell.plugins.loaded, viewerOf, pageOf, formats };
}

/** What a tab keeps and whether it is there. */
export function tabsOf(
  store: WorkspaceStore,
): Pick<ViewersView, "textPlace" | "fileLeft" | "hasTab" | "onTabs"> {
  return {
    hasTab: (tabId) => findTab(store.getState(), tabId) !== undefined,
    onTabs: store.subscribe,
    textPlace: (tabId, element, path) => {
      const tab = findTab(store.getState(), tabId);
      const of = { element, path: textFileIn(tab, path) };
      return {
        ...textPlaceIn(tab, of),
        path: of.path,
        keep: (left) =>
          keepTextPlace({ workspace: store.getState(), dispatch: store.dispatch }, tabId, of, left),
      };
    },
    fileLeft: (tabId, path) => fileLeftIn(findTab(store.getState(), tabId), path),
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
