import type { PluginDto, VfsPathDto } from "@fdash-app/contracts";
import {
  activeTab,
  hasContentRules,
  type InputMode,
  needsTouchLayout,
  type OpenBesideContext,
  OpenedByName,
  openViewer,
  pageById,
  screenById,
  type ToldByContent,
  type ViewedFile,
  type ViewerControls,
  type ViewerMatches,
  type ViewerOption,
  viewedName,
  viewerById,
} from "@fdash-app/web-core";
import type { TFunction } from "i18next";
import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { useSettings } from "../settings/use-settings.ts";
import type { WorkspaceStore } from "../workspace/workspace-store.ts";
import { useViewerMatches } from "./use-viewer-matches.ts";
import { useViewerQuestion } from "./use-viewer-question.ts";

export interface ViewerDeps {
  readonly t: TFunction;
  readonly plugins: readonly PluginDto[];
  readonly input: InputMode;
  /** Remembers a viewer for these extensions, whatever is chosen for others. */
  readonly saveDefaultViewers: (chosen: Readonly<Record<string, string>>, done: string) => void;
  /** Downloads a file ("Download" in "Open with…"). */
  readonly download: (path: VfsPathDto) => void;
  readonly store: WorkspaceStore;
  /** What decides where a viewer opens, asked when it does: the window may change while the probe runs. */
  readonly openContext: () => OpenBesideContext;
}

/**
 * The viewers of plugins (brief 8.7, owner decision 2026-12-21): which open a file (web-core
 * `viewersFor`, with the user's "Always use" choices from the settings), opening it in a
 * tab (web-core `openViewer`) and the "Open with…" question. Commands reach it through `ViewerControls`. Opening a file asks
 * the content probe (ADR-0034, `open` look, cached per file revision), so a file whose content tells another type
 * than its name opens in that type's viewer. The tab does not wait for the answer (web-core `OpenedByName`); counting viewers (whether View is
 * offered) uses what is known of the type already.
 */
export function useViewers(deps: ViewerDeps) {
  const { t, plugins, input, saveDefaultViewers, download, store } = deps;
  const { data: saved, isPending } = useSettings();
  const settings = saved?.settings;
  const { matchesOf, probedMatches, contentTypes, fileTypes } = useViewerMatches(plugins, input);
  const openContext = useRef(deps.openContext);
  openContext.current = deps.openContext;

  /** Shows the file in a tab; asked again after the probe, the workspace may have changed meanwhile. */
  const show = useCallback((path: VfsPathDto, viewer: ViewerOption, opener: string) => {
    openViewer(openContext.current(), { viewerId: viewer.id, path, opener });
  }, []);
  const { ask, chooseViewer, ...asked } = useViewerQuestion({
    ...{ t, plugins, input, probedMatches, saveDefaultViewers, download, store, show },
  });

  const [byName] = useState(() => new OpenedByName(() => openContext.current()));

  const toldOf = useCallback(
    (file: ViewedFile, opener: string): ToldByContent => {
      const { path, name } = file;
      const probed = probedMatches(file);
      return {
        told: probed.then(({ viewers }) => viewers[0]?.id),
        ask: () => void probed.then((matches) => ask({ path, name, matches, opener })),
      };
    },
    [probedMatches, ask],
  );
  // Tabs that were stored before the answer came, and copies of such a tab.
  const left = useSyncExternalStore(store.subscribe, () => byName.left(store.getState()).join(" "));
  // Which viewer is the right one depends on the choices in the settings.
  const isLoaded = plugins.length > 0 && !isPending;
  useEffect(() => {
    if (left !== "" && isLoaded)
      byName.resume(({ path, opener }) => toldOf({ path, name: viewedName({ path }) }, opener));
  }, [left, isLoaded, byName, toldOf]);

  const controls = useMemo(
    (): ViewerControls => ({
      count: (file) => matchesOf(file.name, contentTypes.best(file)).viewers.length,
      view: (file) => {
        const { path, name } = file;
        const opener = activeTab(store.getState()).id;
        const askFor = (matches: ViewerMatches) => ask({ path, name, matches, opener });
        const open = (matches: ViewerMatches) => {
          const [first] = matches.viewers;
          // No viewer opens what the content is: ask, as "Open with…" does.
          if (first === undefined) askFor(matches);
          else show(path, first, opener);
        };
        const known = hasContentRules(fileTypes) ? contentTypes.known(file, "open") : null;
        if (known !== undefined) {
          open(matchesOf(name, known));
          return;
        }
        const [likely] = matchesOf(name, contentTypes.best(file)).viewers;
        if (likely === undefined) void probedMatches(file).then(open);
        else byName.open({ file: { viewerId: likely.id, path, opener }, ...toldOf(file, opener) });
      },
      chooseViewer,
    }),
    [matchesOf, probedMatches, toldOf, contentTypes, fileTypes, byName, show, store, ask, chooseViewer],
  );

  // A viewer for a mouse alone stays open when the input turns to touch (a tablet taken off its keyboard):
  // which viewers fit is for choosing one, and for a workspace restored on a phone.
  const mouse = useRef<InputMode | null>(null);
  if (!needsTouchLayout(input)) mouse.current = input;
  const openInput = mouse.current ?? input;

  return {
    controls,
    ...asked,
    /** The viewer with an id, when it can be shown here (web-core `viewerById`). */
    viewerOf: useCallback((id: string) => viewerById(plugins, id, openInput), [plugins, openInput]),
    /** The page of a plugin's own with an id (web-core `pageById`). */
    pageOf: useCallback((id: string) => pageById(plugins, id, openInput), [plugins, openInput]),
    /** The described screen with an id, which a plugin offers in place of a page (web-core `screenById`). */
    screenOf: useCallback((id: string) => screenById(plugins, id), [plugins]),
    /** The theme the pages follow; a change is sent to the open pages. */
    themeKey: settings?.theme ?? "system",
  };
}
