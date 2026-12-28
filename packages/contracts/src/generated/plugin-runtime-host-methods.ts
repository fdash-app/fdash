// Generated from packages/contracts/wit by tooling/wit-codegen (ADR-0023). Do not edit:
// change the WIT and run `pnpm gen:plugin-runtime`.

import { z } from "zod";
import type { RuntimeMethod } from "./plugin-runtime-methods.ts";
import {
  AnswerSchema,
  CallIdSchema,
  EntrySchema,
  FileChangeSchema,
  FileRefSchema,
  HttpRequestSchema,
  HttpResponseSchema,
  JsonValueSchema,
  KvScopeSchema,
  ListingSchema,
  LogLevelSchema,
  MountIdSchema,
  OutputDecisionSchema,
  ProgressUpdateSchema,
  QuestionSchema,
  StreamIdSchema,
  TextBytesSchema,
  TextEncodingSchema,
  TimeMsSchema,
  VfsPathSchema,
} from "./plugin-runtime-schemas.ts";

/** Named parameters of `log.write`. */
export const LogWriteParamsSchema = z.object({
  level: LogLevelSchema,
  message: z.string(),
  fields: JsonValueSchema.optional(),
});

/** Named parameters of `kv.get`. */
export const KvGetParamsSchema = z.object({
  call: CallIdSchema,
  scope: KvScopeSchema,
  key: z.string(),
});
/** Result of `kv.get` when it succeeds. */
export const KvGetResultSchema = JsonValueSchema.nullable();

/** Named parameters of `kv.set`. */
export const KvSetParamsSchema = z.object({
  call: CallIdSchema,
  scope: KvScopeSchema,
  key: z.string(),
  value: JsonValueSchema,
});
/** Result of `kv.set` when it succeeds. */
export const KvSetResultSchema = z.null();

/** Named parameters of `kv.delete`. */
export const KvDeleteParamsSchema = z.object({
  call: CallIdSchema,
  scope: KvScopeSchema,
  key: z.string(),
});
/** Result of `kv.delete` when it succeeds. */
export const KvDeleteResultSchema = z.null();

/** Named parameters of `kv.list`. */
export const KvListParamsSchema = z.object({
  call: CallIdSchema,
  scope: KvScopeSchema,
  prefix: z.string().optional(),
});
/** Result of `kv.list` when it succeeds. */
export const KvListResultSchema = z.array(z.string());

/** Named parameters of `settings.get`. */
export const SettingsGetParamsSchema = z.object({
  call: CallIdSchema,
});
/** Result of `settings.get` when it succeeds. */
export const SettingsGetResultSchema = JsonValueSchema;

/** Named parameters of `settings.set`. */
export const SettingsSetParamsSchema = z.object({
  call: CallIdSchema,
  values: JsonValueSchema,
});
/** Result of `settings.set` when it succeeds. */
export const SettingsSetResultSchema = JsonValueSchema;

/** Named parameters of `source.read`. */
export const SourceReadParamsSchema = z.object({
  call: CallIdSchema,
  mount: MountIdSchema,
  offset: z.int().min(0),
  length: z.int().min(0),
});
/** Result of `source.read` when it succeeds. */
export const SourceReadResultSchema = StreamIdSchema;

/** Named parameters of `files.stat`. */
export const FilesStatParamsSchema = z.object({
  call: CallIdSchema,
  path: VfsPathSchema,
});
/** Result of `files.stat` when it succeeds. */
export const FilesStatResultSchema = EntrySchema;

/** Named parameters of `files.list-dir`. */
export const FilesListDirParamsSchema = z.object({
  call: CallIdSchema,
  path: VfsPathSchema,
  cursor: z.string().optional(),
});
/** Result of `files.list-dir` when it succeeds. */
export const FilesListDirResultSchema = ListingSchema;

/** Named parameters of `files.read-file`. */
export const FilesReadFileParamsSchema = z.object({
  call: CallIdSchema,
  file: FileRefSchema,
  offset: z.int().min(0).optional(),
  length: z.int().min(0).optional(),
});
/** Result of `files.read-file` when it succeeds. */
export const FilesReadFileResultSchema = StreamIdSchema;

/** Named parameters of `files.read-text`. */
export const FilesReadTextParamsSchema = z.object({
  call: CallIdSchema,
  file: FileRefSchema,
  encoding: TextEncodingSchema.optional(),
});
/** Result of `files.read-text` when it succeeds. */
export const FilesReadTextResultSchema = TextBytesSchema;

/** Named parameters of `files.changes`. */
export const FilesChangesParamsSchema = z.object({
  call: CallIdSchema,
  paths: z.array(VfsPathSchema),
});
/** Result of `files.changes` when it succeeds. */
export const FilesChangesResultSchema = z.array(FileChangeSchema);

/** Named parameters of `files.read`. */
export const FilesReadParamsSchema = z.object({
  call: CallIdSchema,
  path: VfsPathSchema,
  offset: z.int().min(0).optional(),
  length: z.int().min(0).optional(),
});
/** Result of `files.read` when it succeeds. */
export const FilesReadResultSchema = StreamIdSchema;

/** Named parameters of `outputs.mkdir`. */
export const OutputsMkdirParamsSchema = z.object({
  call: CallIdSchema,
  path: VfsPathSchema,
});
/** Result of `outputs.mkdir` when it succeeds. */
export const OutputsMkdirResultSchema = z.null();

/** Named parameters of `outputs.begin`. */
export const OutputsBeginParamsSchema = z.object({
  call: CallIdSchema,
  path: VfsPathSchema,
  stream: StreamIdSchema,
  mtimeMs: TimeMsSchema.optional(),
});
/** Result of `outputs.begin` when it succeeds. */
export const OutputsBeginResultSchema = OutputDecisionSchema;

/** Named parameters of `job.progress`. */
export const JobProgressParamsSchema = z.object({
  call: CallIdSchema,
  update: ProgressUpdateSchema,
});

/** Named parameters of `job.ask`. */
export const JobAskParamsSchema = z.object({
  call: CallIdSchema,
  question: QuestionSchema,
});
/** Result of `job.ask` when it succeeds. */
export const JobAskResultSchema = AnswerSchema;

/** Named parameters of `http.fetch`. */
export const HttpFetchParamsSchema = z.object({
  call: CallIdSchema,
  request: HttpRequestSchema,
});
/** Result of `http.fetch` when it succeeds. */
export const HttpFetchResultSchema = HttpResponseSchema;

/** Named parameters of `screen.next`. */
export const ScreenNextParamsSchema = z.object({
  call: CallIdSchema,
  waitMs: z.int().min(0).max(4294967295).optional(),
});
/** Result of `screen.next` when it succeeds. */
export const ScreenNextResultSchema = z.array(JsonValueSchema);

/** Named parameters of `screen.update`. */
export const ScreenUpdateParamsSchema = z.object({
  call: CallIdSchema,
  update: JsonValueSchema,
});

/** Requests and notifications a plugin sends to the host, by method name. */
export const HOST_METHODS = {
  /** One-way. Never log file content or secrets. */
  "log.write": {
    interface: "log",
    func: "write",
    params: ["level", "message", "fields"],
    paramsSchema: LogWriteParamsSchema,
    resultSchema: null,
  },
  "kv.get": {
    interface: "kv",
    func: "get",
    params: ["call", "scope", "key"],
    paramsSchema: KvGetParamsSchema,
    resultSchema: KvGetResultSchema,
  },
  "kv.set": {
    interface: "kv",
    func: "set",
    params: ["call", "scope", "key", "value"],
    paramsSchema: KvSetParamsSchema,
    resultSchema: KvSetResultSchema,
  },
  "kv.delete": {
    interface: "kv",
    func: "delete",
    params: ["call", "scope", "key"],
    paramsSchema: KvDeleteParamsSchema,
    resultSchema: KvDeleteResultSchema,
  },
  /** Keys in the scope, sorted, optionally only those starting with `prefix`. */
  "kv.list": {
    interface: "kv",
    func: "list",
    params: ["call", "scope", "prefix"],
    paramsSchema: KvListParamsSchema,
    resultSchema: KvListResultSchema,
  },
  /**
   * The values that hold on the device the call comes from. A field that was never saved has its default since API
   * 0.6.3; before, it was absent.
   */
  "settings.get": {
    interface: "settings",
    func: "get",
    params: ["call"],
    paramsSchema: SettingsGetParamsSchema,
    resultSchema: SettingsGetResultSchema,
  },
  /**
   * Changes the fields named in `values` for that device and answers all, as `get` does (API 0.6.3, only for the
   * running call of a screen). An undeclared or secret field, or a value that a field does not take, is
   * `invalid-input` and changes nothing.
   */
  "settings.set": {
    interface: "settings",
    func: "set",
    params: ["call", "values"],
    paramsSchema: SettingsSetParamsSchema,
    resultSchema: SettingsSetResultSchema,
  },
  /** Up to `length` bytes from `offset` on a new stream; fewer only at the end of the file. */
  "source.read": {
    interface: "source",
    func: "read",
    params: ["call", "mount", "offset", "length"],
    paramsSchema: SourceReadParamsSchema,
    resultSchema: SourceReadResultSchema,
  },
  "files.stat": {
    interface: "files",
    func: "stat",
    params: ["call", "path"],
    paramsSchema: FilesStatParamsSchema,
    resultSchema: FilesStatResultSchema,
  },
  "files.listDir": {
    interface: "files",
    func: "listDir",
    params: ["call", "path", "cursor"],
    paramsSchema: FilesListDirParamsSchema,
    resultSchema: FilesListDirResultSchema,
  },
  /**
   * The file's bytes from `offset` (default 0), at most `length` (default: to the end) on a new stream; fewer only at
   * the end of the file (API 0.6.3).
   */
  "files.readFile": {
    interface: "files",
    func: "readFile",
    params: ["call", "file", "offset", "length"],
    paramsSchema: FilesReadFileParamsSchema,
    resultSchema: FilesReadFileResultSchema,
  },
  /**
   * The text of a file, whatever its encoding is, as the text viewer finds it out: a byte order mark decides and is
   * left out, bytes that are no text are U+FFFD. An `encoding` that is given holds instead, whatever the file says of
   * itself (API 0.6.3).
   */
  "files.readText": {
    interface: "files",
    func: "readText",
    params: ["call", "file", "encoding"],
    paramsSchema: FilesReadTextParamsSchema,
    resultSchema: FilesReadTextResultSchema,
  },
  /**
   * Waits until one of these files is another than it was told last, and answers those; one that was not in the call
   * before is told at once (API 0.6.3, only for the running call of a screen). One at a time for each call: a new one
   * ends the one before, which answers none, and with no paths nothing is watched any more. fdash looks only while
   * the user sees the screen. Fails with `cancelled` once the screen is closed.
   */
  "files.changes": {
    interface: "files",
    func: "changes",
    params: ["call", "paths"],
    paramsSchema: FilesChangesParamsSchema,
    resultSchema: FilesChangesResultSchema,
  },
  /** Only for components built before API 0.6.3: `read-file` of a path. */
  "files.read": {
    interface: "files",
    func: "read",
    params: ["call", "path", "offset", "length"],
    paramsSchema: FilesReadParamsSchema,
    resultSchema: FilesReadResultSchema,
  },
  /** Creates a directory below a directory output. */
  "outputs.mkdir": {
    interface: "outputs",
    func: "mkdir",
    params: ["call", "path"],
    paramsSchema: OutputsMkdirParamsSchema,
    resultSchema: OutputsMkdirResultSchema,
  },
  /**
   * Starts one output file. `stream` is a stream the plugin opened with `bytes.open` for this
   * call; the core writes it into a partial file and resolves conflicts first.
   */
  "outputs.begin": {
    interface: "outputs",
    func: "begin",
    params: ["call", "path", "stream", "mtimeMs"],
    paramsSchema: OutputsBeginParamsSchema,
    resultSchema: OutputsBeginResultSchema,
  },
  /** One-way; the host throttles and doubles as the heartbeat. */
  "job.progress": {
    interface: "job",
    func: "progress",
    params: ["call", "update"],
    paramsSchema: JobProgressParamsSchema,
    resultSchema: null,
  },
  /** Fails with `cancelled` when the job is cancelled while waiting. */
  "job.ask": {
    interface: "job",
    func: "ask",
    params: ["call", "question"],
    paramsSchema: JobAskParamsSchema,
    resultSchema: JobAskResultSchema,
  },
  "http.fetch": {
    interface: "http",
    func: "fetch",
    params: ["call", "request"],
    paramsSchema: HttpFetchParamsSchema,
    resultSchema: HttpFetchResultSchema,
  },
  /**
   * Waits for messages of the user interface and takes all there are; an empty list after `wait-ms` without one.
   * Fails with `cancelled` once the screen is closed. One at a time for each call.
   */
  "screen.next": {
    interface: "screen",
    func: "next",
    params: ["call", "waitMs"],
    paramsSchema: ScreenNextParamsSchema,
    resultSchema: ScreenNextResultSchema,
  },
  /** One-way: what changed on the screen. */
  "screen.update": {
    interface: "screen",
    func: "update",
    params: ["call", "update"],
    paramsSchema: ScreenUpdateParamsSchema,
    resultSchema: null,
  },
} as const satisfies Readonly<Record<string, RuntimeMethod>>;
