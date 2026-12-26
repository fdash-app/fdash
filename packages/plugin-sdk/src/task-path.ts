import { fromRuntimeSegment, type pluginRuntime, toRuntimePath } from "@fdash-app/contracts";
import type { FrameFile } from "./page-api.ts";

/**
 * A path a page has (`page.files`, `page.file`) in the form the plugin's server code uses (`t.files`, the
 * operations of a plan), for the input of a task (plugin API 0.6). The other way round there is nothing to do: a page
 * does not read files by the paths of a task.
 */
export const taskPath = (path: FrameFile["path"]): pluginRuntime.VfsPath => toRuntimePath(path);

/**
 * A text that says which file a path means, the same for the same file: for `rowKey`, for `kv`, and to compare two paths, which
 * are objects. fdash's own files have it as `key`.
 */
export const fileKey = ({ rootId, mounts, segments }: pluginRuntime.VfsPath): string =>
  JSON.stringify([
    rootId,
    ...mounts.map(({ source, providerId }) => [providerId, ...source.map(fromRuntimeSegment)]),
    segments.map(fromRuntimeSegment),
  ]);
