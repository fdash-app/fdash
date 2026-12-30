import type { ErrorBody, TabLuggage } from "@fdash-app/contracts";
import {
  activeTab,
  type DetachedTabWindow,
  INITIAL_QUESTION_STATE,
  nameCollator,
  type Platform,
  type QuestionState,
  TabJobs,
  tabForWindow,
} from "@fdash-app/web-core";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useCoreClient } from "../core-client-context.tsx";
import { useFolderPicker } from "../folder-picker/use-folder-picker.ts";
import { useFrameDesk } from "../frames/use-frame-desk.ts";
import { useJobCorner } from "../jobs/use-job-corner.ts";
import { useKeymap } from "../keyboard/use-keymap.ts";
import type { LayoutState } from "../layout/use-layout.ts";
import { useMountsInUse } from "../mounts/use-mounts-in-use.ts";
import { usePageTasks } from "../plugins/use-page-tasks.ts";
import { usePlanAnswered } from "../plugins/use-plan-answered.ts";
import { usePluginOutcomes } from "../plugins/use-plugin-outcomes.ts";
import { useTabDefaults } from "../settings/use-tab-defaults-sync.ts";
import { useShellData } from "../shell/use-shell-data.ts";
import { useStatusMessages } from "../shell/use-status-messages.ts";
import { useWorkspace, type WorkspaceStore } from "../workspace/workspace-store.ts";
import { packTab } from "./pack-tab.ts";
import { useDetachedJobs } from "./use-detached-jobs.ts";
import { useDetachedScreen } from "./use-detached-screen.ts";
import { useQuestionAsked } from "./use-question-asked.ts";
import { useTabCarrier } from "./use-tab-carrier.ts";

/** The user's keys hold also for commands this window does not have: a kind of tab asks for some (`keymapOf`). */
const EVERY_COMMAND = { get: () => true };

export interface DetachedTabDeps {
  /** The way to the app's window, which owns the tab. */
  readonly owner: DetachedTabWindow;
  /** A workspace with the one tab. */
  readonly store: WorkspaceStore;
  /** What came with the tab besides its data. */
  readonly luggage: TabLuggage;
  readonly platform: Platform;
  /** The input, and what this device keeps of its windows. */
  readonly shape: LayoutState;
}

/**
 * What a window with one tab has of the shell (ADR-0038, amendment of 2026-12-26): the plugin's dialogs, the jobs of the tab with
 * their questions, a folder picker and messages. The panels and the settings stay in the app's window.
 */
export function useDetachedTab({ owner, store, luggage, platform, shape }: DetachedTabDeps) {
  const { t } = useTranslation();
  const workspace = useWorkspace(store);
  const tab = activeTab(workspace);
  const data = useShellData(platform);
  const status = useStatusMessages(platform.now);
  const { post } = status;
  const picker = useFolderPicker();
  const { desk, isAttended } = useFrameDesk(store);
  const [questions, setQuestions] = useState<QuestionState>(INITIAL_QUESTION_STATE);
  const [tabJobs] = useState(() => new TabJobs(tab.id));
  useMountsInUse(store, useCoreClient());

  /** For what needs the panels: the user is told what to do, and the plugin that it was not done. */
  const noPanels = useCallback((): ErrorBody => {
    const message = t("viewers.needsMainWindow");
    post(message);
    return { code: "UNSUPPORTED", message };
  }, [t, post]);
  /** They are in the app's window. It may stay behind this one, so the user is told in either case. */
  const openPluginSettings = useCallback(
    (pluginId: string, askedBy: "user" | "plugin") =>
      void owner
        .openSettings(pluginId, askedBy)
        .then((areOpen) =>
          areOpen ? post(t("viewers.settingsOpen")) : post(t("viewers.settingsAlone"), "error"),
        ),
    [owner, post, t],
  );
  const outcomes = usePluginOutcomes({
    t,
    setNotice: post,
    openFolder: noPanels,
    pointer: shape.input,
    onJobStarted: useCallback((jobId, taskId) => tabJobs.jobStarted(jobId, taskId), [tabJobs]),
  });
  const jobs = useDetachedJobs(tabJobs, data);
  const corner = useJobCorner(jobs, data.jobsLoaded, platform.now);
  const tasks = usePageTasks({
    tabJobs,
    jobs: data.knownJobs,
    workspace,
    isAttended,
    plugins: outcomes,
    dismissCard: corner.dismiss,
    onPlan: (planId, state) => screens.open.planChanged(planId, state),
  });
  const everyKey = useKeymap(data.settings.keymap, EVERY_COMMAND);
  // The lists are in the app's window, so a viewer steps through its folder as a new tab would show it.
  const { language } = useTranslation().i18n;
  const tabDefaults = useTabDefaults(data.settings);
  const lists = useMemo(
    () => ({ collator: nameCollator(language), tabDefaults, narrowing: () => null }),
    [language, tabDefaults],
  );
  const close = useCallback(() => store.unsaved.closeWindow(() => owner.close()), [owner, store]);
  const screens = useDetachedScreen({
    lists,
    store,
    platform,
    shape,
    jobs: data.knownJobs,
    preview: outcomes.preview,
    showPlan: outcomes.showPlan,
    openDialogs: outcomes.openDialogs,
    keymap: everyKey,
    isAttended,
    startTask: tasks.start,
    picker,
    openPluginSettings: (pluginId) => openPluginSettings(pluginId, "plugin"),
    noPanels,
    post,
    close,
  });
  usePlanAnswered({ t, jobs: data.knownJobs, plugins: outcomes, post });
  const { openDialogs } = outcomes;
  const carrier = useTabCarrier({ open: screens.open, tabJobs, openDialogs, desk, unsaved: store.unsaved });
  // Before anything of the tab is drawn or opened.
  useState(() => carrier.receive(tab.id, luggage));

  useEffect(() => {
    owner.shown();
    return store.subscribe(() => owner.changed(tabForWindow(activeTab(store.getState()))));
  }, [owner, store]);
  useEffect(() => {
    const tell = () => owner.jobs(tabJobs.ofTab(tab.id));
    tell();
    return tabJobs.subscribe(tell);
  }, [owner, tabJobs, tab.id]);

  const isPacking = useRef(false);
  const attach = useCallback(async () => {
    if (isPacking.current) return;
    isPacking.current = true;
    const packed = await packTab(carrier, store);
    isPacking.current = false;
    if (packed === "unkept") post(t("viewers.attachUnkept"), "error");
    else if (packed === "busy") post(t("viewers.attachBusy"), "error");
    else owner.attach(packed.tab, packed.luggage);
  }, [carrier, owner, store, post, t]);

  return {
    t,
    lists,
    everyKey,
    workspace,
    tab,
    data,
    status,
    picker,
    desk,
    isAttended,
    questions,
    setQuestions,
    noPanels,
    openPluginSettings: useCallback(
      (pluginId: string) => openPluginSettings(pluginId, "user"),
      [openPluginSettings],
    ),
    outcomes,
    jobs,
    corner,
    startTask: tasks.start,
    questionAsked: useQuestionAsked(openDialogs, tabJobs),
    screens,
    /** Closes the window with the tab. */
    close,
    attach,
    /** The app's window did not take the tab back. */
    stay: useCallback(() => carrier.stay(tab.id), [carrier, tab.id]),
  };
}
