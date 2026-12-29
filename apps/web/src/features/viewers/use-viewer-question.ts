import type { PluginDto, VfsPathDto } from "@fdash-app/contracts";
import {
  activeTab,
  findTab,
  type InputMode,
  switchViewer,
  type ViewedFile,
  type ViewerMatches,
  type ViewerOption,
  viewerById,
  viewerData,
} from "@fdash-app/web-core";
import type { TFunction } from "i18next";
import { useCallback, useState } from "react";
import type { WorkspaceStore } from "../workspace/workspace-store.ts";

/** The "Open with…" question: every viewer that opens the file, the default first (maybe none). */
export interface ViewerQuestion {
  readonly path: VfsPathDto;
  readonly name: string;
  readonly matches: ViewerMatches;
  /** The viewer's tab the choice replaces; else it opens a tab, from the tab `opener`. */
  readonly tabId?: string;
  readonly opener: string;
}

export interface ViewerQuestionDeps {
  readonly t: TFunction;
  readonly plugins: readonly PluginDto[];
  readonly input: InputMode;
  /** The file's viewers, by its content too (`useViewerMatches`). */
  readonly probedMatches: (file: ViewedFile) => Promise<ViewerMatches>;
  /** Remembers a viewer for these extensions, whatever is chosen for others. */
  readonly saveDefaultViewers: (chosen: Readonly<Record<string, string>>, done: string) => void;
  /** Downloads a file ("Download" in "Open with…"). */
  readonly download: (path: VfsPathDto) => void;
  readonly store: WorkspaceStore;
  /** Shows the file in a tab of its own, for a question that is about no tab. */
  readonly show: (path: VfsPathDto, viewer: ViewerOption, opener: string) => void;
}

/** The "Open with…" question and its answers, in the app's window and in a window with one tab. */
export function useViewerQuestion(deps: ViewerQuestionDeps) {
  const { t, plugins, input, probedMatches, saveDefaultViewers, download, store, show } = deps;
  const [question, ask] = useState<ViewerQuestion | null>(null);

  // Also with no viewer: the question then offers Download only (owner decision 2026-12-22).
  const chooseViewer = useCallback(
    (file: ViewedFile, tabId?: string) => {
      const opener = activeTab(store.getState()).id;
      void probedMatches(file).then((matches) =>
        ask({
          path: file.path,
          name: file.name,
          matches,
          opener,
          ...(tabId === undefined ? {} : { tabId }),
        }),
      );
    },
    [probedMatches, store],
  );

  /** Opens the file of the question in a viewer; `always` remembers it for the file's extension. */
  const choose = useCallback(
    (viewer: ViewerOption, always: boolean) => {
      if (question === null) return;
      ask(null);
      const { path, tabId, opener } = question;
      if (tabId === undefined) show(path, viewer, opener);
      else {
        const workspace = store.getState();
        const tab = findTab(workspace, tabId);
        const before = tab === undefined ? undefined : viewerData(tab);
        const screen = before === undefined ? undefined : viewerById(plugins, before.viewerId, input)?.screen;
        const isSameScreen = screen !== undefined && screen.id === viewer.screen?.id;
        switchViewer({ workspace, dispatch: store.dispatch }, tabId, viewer.id, isSameScreen);
      }
      const { extension } = question.matches;
      if (always && extension !== "") {
        saveDefaultViewers(
          { [extension]: viewer.id },
          t("viewers.remembered", { viewer: viewer.title, extension }),
        );
      }
    },
    [question, show, store, plugins, input, saveDefaultViewers, t],
  );

  /** Downloads the file of the question ("Download" in "Open with…"). */
  const downloadAsked = useCallback(() => {
    if (question === null) return;
    ask(null);
    download(question.path);
  }, [question, download]);

  return {
    question,
    ask,
    chooseViewer,
    choose,
    download: downloadAsked,
    dismissQuestion: useCallback(() => ask(null), []),
  };
}
