import { formatPathText, type PathSegmentDto, type VfsPathDto } from "@fdash-app/contracts";
import {
  type FileList,
  type FilesAround,
  type FrameCallResult,
  fileNeighbours,
  filesAround,
  findTab,
  opensByName,
  type Row,
  type SteppedList,
  steppedList,
  type TabDefaults,
  type TabState,
  viewedName,
  viewerData,
} from "@fdash-app/web-core";
import { useQueries, useQueryClient } from "@tanstack/react-query";
import { useEffect, useMemo, useRef } from "react";
import { CoreCallError } from "../core-call.ts";
import { useCoreClient } from "../core-client-context.tsx";
import { type FolderListing, folderListingQuery, listingQueryKey } from "../panel/listing-queries.ts";
import type { NarrowingOf } from "../panel/use-panel-view.ts";
import { useFileTypes } from "../plugins/use-file-types.ts";
import { usePluginList } from "../plugins/use-plugin-list.ts";
import type { WorkspaceStore } from "../workspace/workspace-store.ts";
import { frameAnswer } from "./frame-answer.ts";

/** How the lists of this window show a folder. */
export interface ListLooks {
  readonly collator: Intl.Collator;
  /** What a new tab starts with. */
  readonly tabDefaults: TabDefaults;
  readonly narrowing: NarrowingOf;
}

const GONE: FrameCallResult = {
  ok: false,
  error: { code: "NOT_FOUND", message: "The folder does not have this file any more" },
};

/** What is known of a file that no listing had. */
const goneFile = (path: VfsPathDto, name: PathSegmentDto): Row => ({
  ...{ path, name, displayName: viewedName({ path }), kind: "file" },
  ...{ mtimeMs: 0, isHidden: false, readOnly: false },
});

/**
 * The files around the one a viewer shows (frame call `viewer.neighbours`), in the list it was opened from (web-core
 * `steppedList`, `fileNeighbours`). The folders of the viewers in `shown` stay loaded, so the pages hear of changes.
 */
export function useNeighbours(store: WorkspaceStore, shown: readonly TabState[], looks: ListLooks) {
  const client = useCoreClient();
  const queryClient = useQueryClient();
  const plugins = usePluginList().data;
  const fileTypes = useFileTypes();
  /** Of each viewer the same function while the plugins are the same. */
  const opensOf = useMemo(() => {
    const byViewer = new Map<string, FileList["opens"]>();
    return (viewerId: string) => {
      const opens = byViewer.get(viewerId) ?? opensByName(plugins ?? [], viewerId, fileTypes);
      byViewer.set(viewerId, opens);
      return opens;
    };
  }, [plugins, fileTypes]);
  /**
   * The newest two listings with a file a viewer asked about, for when that file is gone. Two: a file may vanish while a screen is on
   * its way to it, and the newest listing was seen for the one it still shows.
   */
  const seen = useRef(new Map<string, readonly (readonly Row[])[]>());
  useEffect(() => {
    for (const tabId of seen.current.keys()) {
      if (findTab(store.getState(), tabId) === undefined) seen.current.delete(tabId);
    }
  });
  const latest = useRef({ looks, opensOf });
  latest.current = { looks, opensOf };

  const listOf = (tabId: string) => steppedList(store.getState(), tabId, latest.current.looks.tabDefaults);
  const fileList = (
    tabId: string,
    { sort, showHidden, tab }: SteppedList,
    rows: readonly Row[],
  ): FileList => {
    const { looks: now, opensOf: opensNow } = latest.current;
    const viewer = findTab(store.getState(), tabId);
    const data = viewer === undefined ? undefined : viewerData(viewer);
    return {
      rows,
      options: { sort, showHidden, collator: now.collator },
      narrowing: tab === null ? null : now.narrowing(tab),
      opens: opensNow(data?.viewerId ?? ""),
    };
  };

  /** What stands around a file; when it is gone, in a listing that had it. */
  const read = <Found>(
    of: (list: FileList, name: PathSegmentDto, before?: readonly Row[]) => Found | undefined,
    tabId: string,
    list: FileList,
    name: PathSegmentDto,
  ): Found | undefined => {
    const found = of(list, name);
    const known = seen.current.get(tabId) ?? [];
    if (found !== undefined) {
      if (known[0] !== list.rows) seen.current.set(tabId, [list.rows, ...known.slice(0, 1)]);
      return found;
    }
    for (const before of known) {
      const last = of(list, name, before);
      if (last !== undefined) return last;
    }
    return undefined;
  };

  const folders = new Map(
    shown.flatMap(({ id }) => {
      const list = listOf(id);
      return list === undefined ? [] : [[formatPathText(list.folder), list.folder] as const];
    }),
  );
  const listings = useQueries({
    queries: [...folders.values()].map((folder) => ({
      ...folderListingQuery(client, queryClient, folder),
      // The panel that lists it has asked already; this observer counts too by then.
      refetchOnMount: (query: { getObserversCount(): number }) => query.getObserversCount() <= 1,
    })),
  });
  const rowsOf = new Map([...folders.keys()].map((text, at) => [text, listings[at]?.data?.rows] as const));

  return {
    /** What the answer for a viewer in sight is made of; `undefined` for any other tab. */
    madeOf: (tabId: string): readonly unknown[] | undefined => {
      const list = shown.some(({ id }) => id === tabId) ? listOf(tabId) : undefined;
      if (list === undefined) return undefined;
      const rows = rowsOf.get(formatPathText(list.folder));
      const { options, narrowing, opens } = fileList(tabId, list, rows ?? []);
      const { sort, showHidden, collator } = options;
      return [rows, sort.key, sort.dir, showHidden, collator, narrowing, opens];
    },
    /**
     * The files around one for a viewer's screen, in the list as it is loaded now, also of a tab that is not in `shown` yet;
     * `undefined` when it is not loaded. A file that it never had, as it was gone before the page was loaded, counts where its name
     * would stand.
     */
    around: (tabId: string, path: VfsPathDto): FilesAround | undefined => {
      const list = listOf(tabId);
      const name = path.segments.at(-1);
      if (list === undefined || name === undefined) return undefined;
      const folder = formatPathText(list.folder);
      const rows =
        rowsOf.get(folder) ?? queryClient.getQueryData<FolderListing>(listingQueryKey(folder))?.rows;
      if (rows === undefined) return undefined;
      const files = fileList(tabId, list, rows);
      return read(filesAround, tabId, files, name) ?? filesAround(files, name, [goneFile(path, name)]);
    },
    neighbours: async (tabId: string, path: VfsPathDto): Promise<FrameCallResult> => {
      const asked = listOf(tabId);
      const name = path.segments.at(-1);
      if (asked === undefined || name === undefined) return GONE;
      try {
        const { rows } = await queryClient.ensureQueryData(
          folderListingQuery(client, queryClient, asked.folder),
        );
        // The order may have changed while the folder was read.
        const value = read(fileNeighbours, tabId, fileList(tabId, listOf(tabId) ?? asked, rows), name);
        return value === undefined ? GONE : { ok: true, value };
      } catch (error) {
        if (error instanceof CoreCallError) return frameAnswer({ ok: false, error: error.error });
        throw error;
      }
    },
  };
}
