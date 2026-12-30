import type { JobDto } from "@fdash-app/contracts";
import {
  allTabs,
  deviceKind,
  findTab,
  type InputMode,
  type Keymap,
  type OfferedScreens,
  type OpenDialogs,
  OpenScreens,
  type Platform,
  type Row,
  ScreenClient,
  type ScreenOption,
  type TabState,
  tabScreen,
  type WorkspaceState,
} from "@fdash-app/web-core";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useChangedTexts } from "../changed-texts/use-changed-texts.ts";
import { useCoreClient } from "../core-client-context.tsx";
import type { ShownPlan } from "../plugins/use-plan-preview.ts";
import type { PluginOutcomes } from "../plugins/use-plugin-outcomes.ts";
import { schedule } from "../schedule.ts";
import type { ListLooks } from "../viewers/use-neighbours.ts";
import type { WorkspaceStore } from "../workspace/workspace-store.ts";
import type { ScreensView } from "./screens-context.ts";
import { type ScreenShell, tabScreenHost } from "./tab-screen-host.ts";
import { type TellFilesAround, useFilesAround } from "./use-files-around.ts";

export interface ScreensDeps {
  readonly store: WorkspaceStore;
  readonly workspace: WorkspaceState;
  /** The tabs on screen (web-core `tabsOnScreen`). */
  readonly shown: readonly TabState[];
  readonly offered: OfferedScreens;
  /** How the lists show their folders, for the viewers that step through one. */
  readonly lists: ListLooks;
  readonly rowsOfTab: (tabId: string) => readonly Row[] | undefined;
  /** Every job the core has told of; a new array for every list that came. */
  readonly jobs: readonly JobDto[];
  /** The plan the user is asked about now. */
  readonly preview: ShownPlan | null;
  /** Asks the user about a plan; `false`: they are asked about another one. */
  readonly showPlan: PluginOutcomes["showPlan"];
  readonly openDialogs: Pick<OpenDialogs, "set">;
  readonly shell: ScreenShell;
  readonly platform: Pick<Platform, "newId" | "deviceScreen" | "onLeaving" | "onWindowSignal">;
  readonly input: InputMode;
  readonly keymap: Keymap;
}

/**
 * Keeps the described screens of the tabs open (web-core `OpenScreens`) and tells them what happens in fdash. What they
 * ask of it is done by the shell as it is then.
 */
export function useScreens(deps: ScreensDeps): ScreensView {
  const { store, workspace, shown, jobs, preview, openDialogs, input, keymap } = deps;
  const { locale } = deps.shell;
  const { viewerOf, screenOf: screenOfPage } = deps.offered;
  const screenOf = useCallback(
    (tab: TabState) => tabScreen(tab, { viewerOf, screenOf: screenOfPage }),
    [viewerOf, screenOfPage],
  );
  const client = useCoreClient();
  const latest = useRef(deps);
  latest.current = deps;
  const shows = (tabId: string, screen: ScreenOption) => {
    const tab = findTab(store.getState(), tabId);
    const { offered } = latest.current;
    return tab !== undefined && tabScreen(tab, offered)?.id === screen.id;
  };
  const filesAround = useRef<TellFilesAround>({ now: () => undefined, asked: () => undefined });
  const [open] = useState(
    () =>
      new OpenScreens(({ tabId, screen }) => {
        const { platform } = latest.current;
        return new ScreenClient({
          client,
          pluginId: screen.pluginId,
          screenId: screen.id,
          host: tabScreenHost({
            client,
            store,
            tabId,
            screen,
            isShown: () => shows(tabId, screen),
            rowsOfTab: (id) => latest.current.rowsOfTab(id),
            aroundNow: (path) => filesAround.current.now(tabId, path),
            tellAround: () => filesAround.current.asked(tabId),
            shell: () => latest.current.shell,
          }),
          schedule,
          newId: platform.newId,
          device: () => deviceKind(platform.deviceScreen()),
        });
      }),
  );
  filesAround.current = useFilesAround({ store, shown, lists: deps.lists, open });

  // First, so that one that opens now does not hear of the change twice.
  const lastLocale = useRef(locale);
  useEffect(() => {
    if (lastLocale.current !== locale) open.localeChanged(locale);
    lastLocale.current = locale;
  }, [open, locale]);
  useEffect(() => {
    const tabs = allTabs(workspace);
    open.keep(
      tabs.flatMap((tab) => {
        const screen = screenOf(tab);
        return screen === undefined ? [] : [{ tabId: tab.id, screen, isShown: shown.includes(tab) }];
      }),
      tabs.map(({ id }) => id),
    );
  });
  useEffect(() => () => open.closeAll(), [open]);
  const { onLeaving, onWindowSignal } = deps.platform;
  useEffect(
    () =>
      onWindowSignal((signal) => {
        if (signal === "hidden" || signal === "shown") open.windowSeen(signal === "shown");
      }),
    [open, onWindowSignal],
  );
  useEffect(
    () =>
      onLeaving({
        isUnsent: () => open.isAhead,
        leave: () => open.sendLast(),
        comeBack: () => open.comeBack(),
      }),
    [open, onLeaving],
  );
  useEffect(() => open.jobsChanged(jobs), [open, jobs]);
  const isStarted = preview !== null && jobs.some(({ id }) => id === preview.plan.id);
  useEffect(() => {
    const isAgreed = preview?.sending === true || isStarted;
    open.previewChanged(preview === null ? null : { planId: preview.plan.id, isAgreed });
    openDialogs.set("preview", preview !== null);
  }, [open, preview, isStarted, openDialogs]);
  const changed = useChangedTexts({ store, platform: deps.platform, showPlan: deps.showPlan });
  return useMemo(
    () => ({ screenOf, open, changed, input, keymap }),
    [screenOf, open, changed, input, keymap],
  );
}
