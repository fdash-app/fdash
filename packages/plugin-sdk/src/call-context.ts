import type { PluginAbortSignal, pluginRuntime } from "@fdash-app/contracts";
import type { OpenFile } from "./open-file.ts";

type JsonValue = pluginRuntime.JsonValue;
type VfsPath = pluginRuntime.VfsPath;

/** The key-value store of the plugin for one call (ADR-0020): `global` or the caller's `user` scope. */
export interface CallKv {
  get(scope: pluginRuntime.KvScope, key: string): Promise<JsonValue | null>;
  set(scope: pluginRuntime.KvScope, key: string, value: JsonValue): Promise<void>;
  delete(scope: pluginRuntime.KvScope, key: string): Promise<void>;
  list(scope: pluginRuntime.KvScope, prefix?: string): Promise<string[]>;
}

/** What every handler gets: who it acts for, cancellation, logging, storage and settings. */
export interface CallContext {
  readonly call: pluginRuntime.CallInfo;
  /** Aborted when the core no longer needs the answer (a cancelled job, a closed request). */
  readonly signal: PluginAbortSignal;
  readonly log: pluginRuntime.HostLog;
  readonly kv: CallKv;
  /**
   * The plugin's settings (manifest `contributes.settings`) that hold on the device the call comes from, secrets
   * included. Since plugin API 0.6.3 a field that was never saved has the default of the manifest.
   */
  settings(): Promise<JsonValue>;
  /**
   * Whether fdash offered a capability in the handshake: one the plugin `uses` and adapts to.
   */
  offered(capability: string): boolean;
}

/** Read-only files of a task (brief 8.8): what the manifest's `fs` permission allows. */
export interface TaskFiles {
  stat(path: VfsPath): Promise<pluginRuntime.Entry>;
  /** Every entry of a folder, page by page. */
  list(path: VfsPath): AsyncIterable<pluginRuntime.Entry>;
  /**
   * The file at `path`, of which `stat` or `list` told `entry`. It asks fdash nothing, so open as many as you like.
   * An archive may not tell the size of a file in it: `size` is `undefined` then, and `stream` gives all its bytes. For an entry
   * whose type says that it has a size, that of the file does too.
   */
  open<Entry extends Pick<pluginRuntime.Entry, "name" | "kind" | "size">>(
    path: VfsPath,
    entry: Entry,
  ): OpenFile & { readonly size: Entry["size"] };
  /**
   * The file's bytes as chunks, optionally from `offset` and at most `length`.
   * @deprecated Goes in plugin API 0.7: `open(path, entry).stream(range)`.
   */
  read(
    path: VfsPath,
    range?: { readonly offset?: number; readonly length?: number },
  ): AsyncIterable<Uint8Array>;
}
