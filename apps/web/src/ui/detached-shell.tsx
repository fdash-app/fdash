import type { PluginDto } from "@fdash-app/contracts";
import { UiRoot } from "@fdash-app/ui-kit";
import {
  DEFAULT_INPUT,
  type DetachedNotice,
  type DeviceStateStore,
  HIDDEN_FRAMES,
  keymapOf,
  pageById,
  viewerById,
} from "@fdash-app/web-core";
import { useCallback, useEffect, useMemo, useRef } from "react";
import { FrameDeskProvider } from "../features/frames/frame-desk-context.ts";
import { FrameLayer } from "../features/frames/frame-layer.tsx";
import { useJobActions, useRootsEvents } from "../features/jobs/use-jobs.ts";
import { useKeyboard } from "../features/keyboard/use-keyboard.ts";
import { useLayout } from "../features/layout/use-layout.ts";
import { createFormatters } from "../features/panel/format.ts";
import { usePathStyle } from "../features/paths/path-style-context.tsx";
import { usePluginList } from "../features/plugins/use-plugin-list.ts";
import { screenReset } from "../features/screens/screen-reset.ts";
import { ScreensProvider } from "../features/screens/screens-context.ts";
import { jobContext } from "../features/shell/job-context.ts";
import type { RunExtra } from "../features/shell/use-shell-context.ts";
import { useTabPages } from "../features/viewers/use-tab-pages.ts";
import { tabsOf, ViewersProvider, type ViewersView } from "../features/viewers/viewers-context.ts";
import { type DetachedContext, detachedCommandRegistry } from "../features/windows/detached-commands.ts";
import { DETACHED_NOTICES } from "../features/windows/detached-notices.ts";
import { runInWindow } from "../features/windows/run-in-window.ts";
import { type DetachedTabDeps, useDetachedTab } from "../features/windows/use-detached-tab.ts";
import { useDetachedViewer } from "../features/windows/use-detached-viewer.ts";
import { contentOf } from "../tab-kinds/tab-contents.ts";
import { standingMessages } from "./app-shell-parts.ts";
import { DetachedJobs } from "./detached-jobs.tsx";
import { useDetachedMenu } from "./detached-menu.tsx";
import { FolderPicker } from "./folder-picker.tsx";
import { jobsModel } from "./job-items.ts";
import { JobQuestions } from "./job-questions.tsx";
import { OpenWithQuestion } from "./open-with-question.tsx";
import { PluginDialogs } from "./plugin-dialogs.tsx";
import { UnsavedDialog } from "./unsaved-dialog.tsx";
import { useDocumentTitle } from "./use-document-title.ts";

export interface DetachedShellProps extends Omit<DetachedTabDeps, "shape"> {
  readonly deviceState: DeviceStateStore;
  readonly notice: { readonly notice: DetachedNotice } | null;
}

const NO_PLUGINS: readonly PluginDto[] = [];
/** Every job this window is told of is its own. */
const NONE_ELSEWHERE: ReadonlySet<string> = new Set();

/**
 * One tab over a whole window: what its kind draws there, its page, and what its plugin needs of a shell (`useDetachedTab`). No
 * panels, and the settings open in the app's window; what needs the panels needs the tab attached back.
 */
export function DetachedShell(props: DetachedShellProps) {
  const { store, notice, platform } = props;
  const paths = usePathStyle();
  const shape = useLayout(props.deviceState, platform);
  const state = useDetachedTab({ ...props, shape });
  const { t, workspace, tab, data, status, picker, desk, outcomes, jobs, corner } = state;
  const { attach, stay, setQuestions, lists, noPanels, everyKey } = state;
  const { post } = status;
  const { settings, roots, locations } = data;
  const plugins = usePluginList().data;
  const installed = plugins ?? NO_PLUGINS;
  const viewer = useDetachedViewer({
    ...{ t, store, platform, post, plugins: installed, input: shape.input, save: data.save },
  });
  const formats = useMemo(() => createFormatters(settings), [settings]);
  useDocumentTitle(platform, workspace, []);
  useEffect(() => {
    if (notice === null) return;
    // The app's window did not take the tab back, or is not there.
    stay();
    post(t(DETACHED_NOTICES[notice.notice]), "error");
  }, [notice, post, stay, t]);

  const registry = useMemo(detachedCommandRegistry, []);
  const { run: runJobAction } = useJobActions();
  useRootsEvents();
  const context = (): DetachedContext => ({
    attach: () => void attach(),
    close: state.close,
    workspace,
    viewers: viewer.tabViewers,
    settingsAvailable: !data.settingsQuery.isError,
    openPluginSettings: state.openPluginSettings,
    screenReset: screenReset(t, state.screens.open, post),
    ...jobContext({ t, paths, jobs, runJobAction, corner, status, setQuestions, plugins: outcomes }),
  });
  const latest = useRef(context);
  latest.current = context;
  const isEnabled = useCallback((id: string) => registry.isEnabled(id, latest.current()), [registry]);
  const run = useCallback(
    (id: string, { targetJobId }: RunExtra = {}) =>
      void registry.execute(id, {
        ...latest.current(),
        ...(targetJobId === undefined ? {} : { targetJobId }),
      }),
    [registry],
  );
  const keymap = useMemo(
    () => keymapOf(everyKey, (id) => registry.get(id) !== undefined),
    [everyKey, registry],
  );
  useKeyboard({ platform, keymap, run, registry, isEnabled, workspace, onType: () => undefined });

  const { button, menu } = useDetachedMenu({
    ...{ tab, roots, registry, context, keymap, run, plugins: installed },
  });
  const view: ViewersView = {
    menu: button,
    loaded: plugins !== undefined,
    // Only a window for a mouse gets here; a page that needs one stays when the pointer changes.
    viewerOf: useCallback((id: string) => viewerById(installed, id, DEFAULT_INPUT), [installed]),
    pageOf: useCallback((id: string) => pageById(installed, id, DEFAULT_INPUT), [installed]),
    run: (_tabId, id) => run(id),
    commandOn: (_tabId, id) => registry.get(id),
    formats,
    ...tabsOf(store),
  };
  const pages = useTabPages({
    store,
    workspace,
    shown: [tab],
    keymap,
    viewers: view,
    commandOn: view.commandOn,
    runOnTab: view.run,
    shell: {
      noPanels,
      runOnFile: runInWindow({
        plugins: installed,
        noPanels,
        invoke: (command, selection, mayOpen) =>
          outcomes.invokeForPage(
            { ...command, request: { selection: [...selection], layout: "dual" } },
            mayOpen,
          ),
      }),
      isAttended: state.isAttended,
      openFolder: () => false,
      rowsOfTab: () => undefined,
      lists,
      startTask: state.startTask,
      jobs: data.knownJobs,
    },
    onNotice: post,
  });
  const { Window } = contentOf(tab);
  const jobsShown = jobsModel(
    t,
    paths,
    corner,
    jobs,
    run,
    (id, targetJobId) => registry.isEnabled(id, { ...context(), targetJobId }),
    () => [],
  );
  return (
    <UiRoot
      ref={shape.measure}
      input={shape.input}
      theme={settings.theme}
      density={settings.density}
      itemSize={settings.itemSize}
      className="overscroll-none"
    >
      <FrameDeskProvider value={desk}>
        <ViewersProvider value={view}>
          <ScreensProvider value={state.screens}>
            <div className="flex h-full min-h-0 flex-col">
              <div className="min-h-0 flex-1">{Window === null ? null : <Window tab={tab} />}</div>
              <DetachedJobs
                t={t}
                jobs={jobsShown}
                isEmpty={jobs.length === 0}
                status={{
                  // Keys that are wrong are told where they can be changed.
                  message: status.message(
                    standingMessages(t, data.connected, data.settingsQuery, { ...keymap, invalid: [] }),
                  ),
                  run,
                }}
              />
            </div>
            <div className="contents">
              <FrameLayer
                desk={desk}
                pages={pages}
                limits={HIDDEN_FRAMES[shape.input]}
                platform={platform}
                themeKey={settings.theme}
              />
            </div>
            <JobQuestions
              jobs={jobs}
              elsewhere={NONE_ELSEWHERE}
              onAsked={state.questionAsked}
              loaded={data.jobsLoaded}
              roots={roots}
              formats={formats}
              questions={state.questions}
              onQuestions={setQuestions}
              onNotice={post}
            />
            {menu}
            <OpenWithQuestion viewers={viewer} />
            <UnsavedDialog store={store} roots={roots} />
            <PluginDialogs plugins={outcomes} platform={platform} formats={formats} onNotice={post} />
            {picker.request === null ? null : (
              <FolderPicker
                request={picker.request}
                openTabs={[]}
                locations={locations}
                groups={[]}
                onChoose={picker.finish}
                onCancel={() => picker.finish(null)}
              />
            )}
          </ScreensProvider>
        </ViewersProvider>
      </FrameDeskProvider>
    </UiRoot>
  );
}
