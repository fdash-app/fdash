import { z } from "zod";
import { VfsPathTextSchema } from "../common.ts";
import {
  CapabilityQuery,
  PluginFileUrlQuery,
  PluginFileUrlResponseSchema,
  PluginIdParams,
} from "../plugins/plugin-dto.ts";
import type { RouteContract } from "./route.ts";
import {
  FileEncodingSchema,
  TEXT_QUERY_MAX_LENGTH,
  TEXT_ROUTES_PATH,
  TextDirectionSchema,
  TextEncodingSchema,
  TextLinesItemSchema,
  TextMatchCaseSchema,
  TextMatchesItemSchema,
} from "./text-scans.ts";

/** A place or a number of bytes in a query. */
const ByteTextSchema = z.string().regex(/^(?:0|[1-9][0-9]{0,14})$/);
/** The number of a line in a query; the first one is 1. */
const LineTextSchema = z.string().regex(/^[1-9][0-9]{0,14}$/);

/** Which line is asked for: exactly one of the two. */
const LINE_QUESTION = {
  encoding: TextEncodingSchema,
  byte: ByteTextSchema.optional(),
  line: LineTextSchema.optional(),
};
/** What is searched for, and where. */
const MATCHES_QUESTION = {
  encoding: TextEncodingSchema,
  query: z
    .string()
    .min(1)
    .max(TEXT_QUERY_MAX_LENGTH)
    .regex(/^[^\r\n]+$/),
  matchCase: TextMatchCaseSchema.optional(),
  from: ByteTextSchema.optional(),
  to: ByteTextSchema.optional(),
  direction: TextDirectionSchema.optional(),
  /** At most `TEXT_MATCHES_MAX`. */
  limit: z.string().regex(/^(?:0|[1-9][0-9]{0,4})$/),
};
/** The file at `path`, read by the user for the plugin `plugin`. */
const FILE_FOR_PLUGIN = { path: VfsPathTextSchema, plugin: PluginIdParams.shape.id };

/** Search and line numbers of large text files, for a page that shows a part of one (ADR-0051, API 6.3.0). */
export const textRoutes = {
  /**
   * A capability for the two routes below, for one file, as `pluginFileUrl` is one for its content: for an enabled
   * plugin whose manifest grants `permissions.fs: "read"`, a file the caller may read. Neither token does the work
   * of the other.
   */
  pluginTextUrl: {
    method: "GET",
    path: "/plugins/:id/text-url",
    params: PluginIdParams,
    query: PluginFileUrlQuery,
    response: PluginFileUrlResponseSchema,
    mutating: false,
  },
  /**
   * The line that holds the byte `byte`, or the start of the line number `line`: exactly one of them. A number past
   * the end answers the last line. A line feed at the end of the file starts no further line. The answer is a stream
   * of JSON lines (`TextLinesItemSchema`), `line` and then `end` the last of them; whoever closes it ends the scan.
   * Headers as `capabilityContent`.
   */
  textLines: {
    method: "GET",
    path: `${TEXT_ROUTES_PATH}/lines`,
    query: CapabilityQuery.extend(LINE_QUESTION),
    response: null,
    items: TextLinesItemSchema,
    mutating: false,
    streaming: "response",
    identity: "none",
  },
  /**
   * The places where the text `query` is found, of those that begin at `from` (the beginning) or later and before
   * `to` (the end): the first `limit` of them, or with `direction=back` the last ones, the very last first. With `limit=0` how
   * many there are in each part of the file. `query` is plain text without a line break; case is ignored unless
   * `matchCase=true`. Matches do not overlap. The answer is a stream as that of `textLines`, of
   * `TextMatchesItemSchema`.
   */
  textMatches: {
    method: "GET",
    path: `${TEXT_ROUTES_PATH}/matches`,
    query: CapabilityQuery.extend(MATCHES_QUESTION),
    response: null,
    items: TextMatchesItemSchema,
    mutating: false,
    streaming: "response",
    identity: "none",
  },
  /**
   * `textLines` for what fdash itself draws for a plugin: the file is named by its path and read as the caller, so no
   * token is needed. The plugin has to be enabled and to have `permissions.fs: "read"`, now and while the scan runs. An
   * address of its own, because the ones above answer without a caller and to any origin.
   */
  fileLines: {
    method: "GET",
    path: "/fs/lines",
    query: z.object({ ...FILE_FOR_PLUGIN, ...LINE_QUESTION }),
    response: null,
    items: TextLinesItemSchema,
    mutating: false,
    streaming: "response",
  },
  /**
   * The encoding of a file whose bytes are not UTF-8 and have no byte order mark, asked as `fileLines`: the likeliest one, as all of
   * a file up to 2 MiB tells it, or the 64 KiB of a larger one with the byte `byte` (the beginning). With `encoding` nothing is found
   * out: it answers how that one is read.
   */
  fileEncoding: {
    method: "GET",
    path: "/fs/encoding",
    query: z.object({
      ...FILE_FOR_PLUGIN,
      byte: ByteTextSchema.optional(),
      encoding: TextEncodingSchema.optional(),
    }),
    response: FileEncodingSchema,
    mutating: false,
  },
  /** `textMatches`, asked as `fileLines`. */
  fileMatches: {
    method: "GET",
    path: "/fs/matches",
    query: z.object({ ...FILE_FOR_PLUGIN, ...MATCHES_QUESTION }),
    response: null,
    items: TextMatchesItemSchema,
    mutating: false,
    streaming: "response",
  },
} as const satisfies Record<string, RouteContract>;
