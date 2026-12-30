import type { PluginDto, VfsPathDto } from "@fdash-app/contracts";
import {
  activeTab,
  CHOICES_SETTING,
  findTab,
  hasEditors,
  type InputMode,
  type OpenerKind,
  openerKindOf,
  switchViewer,
  type TabViewerControls,
  type ViewedFile,
  type ViewerMatches,
  type ViewerOption,
  viewerById,
  viewerData,
} from "@fdash-app/web-core";
import type { TFunction } from "i18next";
import { useCallback, useMemo, useState } from "react";
import type { SystemOpening } from "../system-open/use-system-open.ts";
import type { WorkspaceStore } from "../workspace/workspace-store.ts";
import type { useViewerMatches } from "./use-viewer-matches.ts";

/** The "Open with…" question: every viewer and editor that opens the file, the default of each first (maybe none). */
export interface ViewerQuestion {
  readonly path: VfsPathDto;
  readonly name: string;
  readonly matches: ViewerMatches;
  readonly editors: ViewerMatches;
  /** The system's default program is offered too (desktop app, outside an archive). */
  readonly system: boolean;
  /** The viewer's tab the choice replaces; else it opens a tab, from the tab `opener`. */
  readonly tabId?: string;
  readonly opener: string;
}

export interface ViewerQuestionDeps {
  readonly t: TFunction;
  readonly plugins: readonly PluginDto[];
  readonly input: InputMode;
  /** Which viewers and editors open a file, by its name or by its content too (`useViewerMatches`). */
  readonly matches: ReturnType<typeof useViewerMatches>;
  /** Remembers a viewer, or an editor, for these extensions, whatever is chosen for others. */
  readonly saveDefault: (
    change: Partial<Record<(typeof CHOICES_SETTING)[OpenerKind], Readonly<Record<string, string>>>>,
    done: string,
  ) => void;
  /** Downloads a file ("Download" in "Open with…"). */
  readonly download: (path: VfsPathDto) => void;
  /** The system's program for a file, where there is one to ask. */
  readonly system: SystemOpening;
  readonly store: WorkspaceStore;
  /** Shows the file in a tab of its own, for a question that is about no tab. */
  readonly show: (path: VfsPathDto, viewer: ViewerOption, opener: string) => void;
}

/**
 * The "Open with…" question and its answers, and what changes what shows the file of a tab, in the app's window and in a
 * window with one tab.
 */
export function useViewerQuestion(deps: ViewerQuestionDeps) {
  const { t, plugins, input, matches, saveDefault, download, system, store, show } = deps;
  const { matchesOf, offered, probedMatches, contentTypes } = matches;
  const [question, ask] = useState<ViewerQuestion | null>(null);

  /** The question about a file, with what its content tells of both. */
  const askAbout = useCallback(
    async (file: ViewedFile, about: { readonly opener: string; readonly tabId?: string }) => {
      const [viewers, editors] = await Promise.all([probedMatches(file), probedMatches(file, "editors")]);
      const listed = offered(file.name, editors, "editors");
      const offers = system.offers(file.path);
      ask({ path: file.path, name: file.name, matches: viewers, editors: listed, system: offers, ...about });
    },
    [probedMatches, offered, system],
  );

  // Also with no viewer: the question then offers Download only (owner decision 2026-12-22).
  const chooseViewer = useCallback(
    (file: ViewedFile, tabId?: string) => {
      const opener = activeTab(store.getState()).id;
      void askAbout(file, { opener, ...(tabId === undefined ? {} : { tabId }) });
    },
    [askAbout, store],
  );

  /** Puts a viewer or an editor in the place of the one that a tab shows its file with. */
  const putInTab = useCallback(
    (tabId: string, viewer: ViewerOption) => {
      const workspace = store.getState();
      const tab = findTab(workspace, tabId);
      const before = tab === undefined ? undefined : viewerData(tab);
      const screen = before === undefined ? undefined : viewerById(plugins, before.viewerId, input)?.screen;
      const isSameScreen = screen !== undefined && screen.id === viewer.screen?.id;
      switchViewer({ workspace, dispatch: store.dispatch }, tabId, viewer.id, isSameScreen);
    },
    [store, plugins, input],
  );

  const tabViewers = useMemo(
    (): TabViewerControls => ({
      count: (file, of = "viewers") =>
        offered(file.name, matchesOf(file.name, contentTypes.best(file), of), of).viewers.length,
      kindOf: (viewerId) => openerKindOf(plugins, viewerId),
      hasEditors: hasEditors(plugins),
      switchTo: (file, tabId, of) =>
        void probedMatches(file, of).then(({ viewers: [first] }) => {
          if (first === undefined) chooseViewer(file, tabId);
          else putInTab(tabId, first);
        }),
      chooseViewer,
    }),
    [matchesOf, offered, probedMatches, contentTypes, plugins, chooseViewer, putInTab],
  );

  /** Opens the file of the question in a viewer or an editor; `always` remembers it for the file's extension. */
  const choose = useCallback(
    (viewer: ViewerOption, always: boolean) => {
      if (question === null) return;
      ask(null);
      const { path, tabId, opener } = question;
      if (tabId === undefined) show(path, viewer, opener);
      else putInTab(tabId, viewer);
      const { extension } = question.matches;
      if (always && extension !== "") {
        saveDefault(
          { [CHOICES_SETTING[openerKindOf(plugins, viewer.id)]]: { [extension]: viewer.id } },
          t("viewers.remembered", { viewer: viewer.title, extension }),
        );
      }
    },
    [question, show, putInTab, plugins, saveDefault, t],
  );

  /** Downloads the file of the question ("Download" in "Open with…"). */
  const downloadAsked = useCallback(() => {
    if (question === null) return;
    ask(null);
    download(question.path);
  }, [question, download]);

  /** Gives the file of the question to the system ("Default program" in "Open with…"). */
  const openAsked = useCallback(() => {
    if (question === null) return;
    ask(null);
    system.open(question);
  }, [question, system]);

  return {
    question,
    openWithSystem: openAsked,
    ask: askAbout,
    tabViewers,
    choose,
    download: downloadAsked,
    dismissQuestion: useCallback(() => ask(null), []),
  };
}
