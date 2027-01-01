import { checkViewState, type ErrorBody, type ScreenFile, type VfsPathDto } from "@fdash-app/contracts";
import {
  type CoreClient,
  type FilesAround,
  findTab,
  followShownFile,
  frameJob,
  isSureTab,
  NOT_IN_PAGE,
  type NotForgotten,
  type Row,
  rightViewer,
  rootName,
  type ScreenHost,
  type ScreenNews,
  type ScreenOption,
  saveScreenState,
  screenOpening,
  viewedName,
} from "@fdash-app/web-core";
import type { StartPageTask } from "../plugins/use-page-tasks.ts";
import type { WorkspaceStore } from "../workspace/workspace-store.ts";

/** What screens ask of the shell around them. */
export interface ScreenShell {
  readonly locale: string;
  /** Whether the user is in the screen of this tab: only then may it take them elsewhere (ADR-0045). */
  readonly isAttended: (tabId: string) => boolean;
  readonly startTask: StartPageTask;
  /** These three answer why they did not, `null` when they did: a window of its own has no panels. */
  readonly openPluginSettings: (pluginId: string) => ErrorBody | null;
  readonly showFile: (tabId: string, path: VfsPathDto) => ErrorBody | null;
  readonly viewFile: (tabId: string, path: VfsPathDto) => ErrorBody | null;
  /** The user chooses a folder; `null`: none. */
  readonly pickFolder: (title: string | undefined) => Promise<VfsPathDto | null>;
  readonly closeTab: (tabId: string) => void;
  /** Something of a screen whose tab is closed. */
  readonly tell: (news: ScreenNews | NotForgotten) => void;
}

/** What fdash does for the screen in a tab. `shell` answers with the shell as it is now. */
export function tabScreenHost(options: {
  readonly client: CoreClient;
  readonly store: WorkspaceStore;
  readonly tabId: string;
  readonly screen: ScreenOption;
  /** Whether the tab still shows this screen: another viewer may show the file by now. */
  readonly isShown: () => boolean;
  readonly rowsOfTab: (tabId: string) => readonly Row[] | undefined;
  /** The files around the one it opens with; `undefined` while nobody knows them. */
  readonly aroundNow: (path: VfsPathDto) => FilesAround | undefined;
  /** Sends the screen the files around the one it shows. */
  readonly tellAround: () => void;
  readonly shell: () => ScreenShell;
}): ScreenHost {
  const { client, store, tabId, screen, isShown, rowsOfTab, aroundNow, tellAround, shell } = options;
  const context = () => ({ workspace: store.getState(), dispatch: store.dispatch });
  return {
    opening: () => {
      const opening = screenOpening(findTab(store.getState(), tabId));
      const around = opening.file === undefined ? undefined : aroundNow(opening.file.path);
      return { locale: shell().locale, ...opening, ...(around === undefined ? {} : { around }) };
    },
    whenRight: () => {
      const tab = findTab(store.getState(), tabId);
      return tab === undefined || isSureTab(tab) ? undefined : rightViewer(store, tab, isShown);
    },
    isAttended: () => shell().isAttended(tabId),
    saveState: (state) => {
      const checked = checkViewState(state);
      if (!checked.ok) return refusal("VALIDATION_ERROR", checked.problem);
      const tab = findTab(store.getState(), tabId);
      if (tab !== undefined && isShown()) saveScreenState(context(), tab, checked.state);
      return null;
    },
    showing: (path) => {
      if (isShown()) followShownFile({ ...context(), rowsOfTab }, tabId, path);
    },
    tellAround,
    startTask: (task) => shell().startTask(tabId, screen.pluginId, task),
    cancelTask: (jobId) => client.cancelJob({ params: { id: jobId } }),
    findJob: async (jobId) => {
      const found = await client.getJob({ params: { id: jobId } });
      if (found.ok) return frameJob(found.value, screen.pluginId) ?? "gone";
      return found.error.kind === "api" && found.error.code === "NOT_FOUND" ? "gone" : "unknown";
    },
    openSettings: () => {
      if (!shell().isAttended(tabId)) return NOT_IN_PAGE;
      return shell().openPluginSettings(screen.pluginId);
    },
    showFile: (path, isOpened) => {
      if (!shell().isAttended(tabId)) return NOT_IN_PAGE;
      return isOpened ? shell().viewFile(tabId, path) : shell().showFile(tabId, path);
    },
    chooseFiles: async (title) => {
      if (!shell().isAttended(tabId)) return NOT_IN_PAGE;
      const path = await shell().pickFolder(title);
      return path === null ? [] : [folderFile(path)];
    },
    close: () => shell().closeTab(tabId),
    tell: (news) => shell().tell(news),
  };
}

const refusal = (code: ErrorBody["code"], message: string): ErrorBody => ({ code, message });

function folderFile(path: VfsPathDto): ScreenFile {
  return {
    path,
    kind: "directory",
    displayName: viewedName({ path }) || rootName(path.rootId, []),
  };
}
