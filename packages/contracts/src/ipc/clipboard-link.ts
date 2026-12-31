import { z } from "zod";
import { MAX_PLAN_SOURCES } from "../plans.ts";
import { MAX_STREAM_ID } from "./link-frames.ts";

/**
 * The link between the desktop app and its clipboard helper (ADR-0063): the frames of `link-frames.ts` over the
 * helper's stdin and stdout. The app asks, the helper answers each question once, with its id.
 *
 * Of files that the app offers without a path of the system (`clipboard.offer`) the helper asks in turn, when
 * another program pastes them: for their list (`clipboard.list`) and for their bytes (`clipboard.open`). Each such
 * request has a number of its own, rising, and the bytes of one file come as the stream of that number, with the
 * credit of the frames: they end with END, or ABORT when the file cannot be read to its end.
 */

/** The most UTF-16 units, at most, that fdash's own record of the clipboard has. */
export const CLIPBOARD_RECORD_MAX_LENGTH = 8 * 1024 * 1024;

const IdSchema = z.number().int().nonnegative();
/** The state of the system's clipboard: it changes with every write by any program. */
const TokenSchema = z.number().int().min(0).max(0xffff_ffff);
const ModeSchema = z.enum(["copy", "cut"]);
const PathsSchema = z.array(z.string().min(1).max(32_767)).max(MAX_PLAN_SOURCES);
/** The number of a request of the helper, and of the stream that answers `clipboard.open`. */
const RequestSchema = z.number().int().min(1).max(MAX_STREAM_ID);
const ItemSchema = z.number().int().min(0).max(MAX_PLAN_SOURCES);
/** A file or folder of what is offered, a folder always before what is in it. */
const OfferedItemSchema = z.object({
  /** The names from the top of what was copied down to the item, as they are; the helper refuses unsafe ones. */
  segments: z.array(z.string().min(1).max(4096)).min(1).max(1024),
  folder: z.boolean(),
  /** Of a file, in bytes. Absent: not known. */
  size: z.number().int().nonnegative().optional(),
  /** Milliseconds since the Unix epoch. */
  modified: z.number().int().optional(),
});
/** Text of the app's own, which the helper keeps beside the paths and does not read. */
const RecordSchema = z.string().max(CLIPBOARD_RECORD_MAX_LENGTH);

/** What the app asks. */
export const ClipboardLinkAppMessageSchema = z.discriminatedUnion("type", [
  /** Replaces what the clipboard holds. `paths` may be empty, as for items that have no path of the system. */
  z.object({
    type: z.literal("clipboard.write"),
    id: IdSchema,
    mode: ModeSchema,
    record: RecordSchema,
    paths: PathsSchema,
  }),
  z.object({ type: z.literal("clipboard.read"), id: IdSchema }),
  /** Empties the clipboard if it is still in the state `token`. */
  z.object({ type: z.literal("clipboard.clear"), id: IdSchema, token: TokenSchema }),
  /**
   * Replaces what the clipboard holds with files to be asked for when they are pasted, and the record. `id` names
   * the offer. They are pasted only while the helper runs. Answered with `clipboard.written`.
   */
  z.object({ type: z.literal("clipboard.offer"), id: IdSchema, record: RecordSchema }),
  /** The answer to `clipboard.list`: the whole of what is offered. */
  z.object({
    type: z.literal("clipboard.listed"),
    request: RequestSchema,
    items: z.array(OfferedItemSchema).max(MAX_PLAN_SOURCES),
  }),
  /** The other answer to `clipboard.list`: it cannot be given as a whole. */
  z.object({ type: z.literal("clipboard.refused"), request: RequestSchema }),
]);
export type ClipboardLinkAppMessage = z.infer<typeof ClipboardLinkAppMessageSchema>;

/** What the helper answers. */
export const ClipboardLinkHelperMessageSchema = z.discriminatedUnion("type", [
  z.object({ type: z.literal("clipboard.written"), id: IdSchema }),
  /** A clipboard without files has no paths and no record. */
  z.object({
    type: z.literal("clipboard.content"),
    id: IdSchema,
    token: TokenSchema,
    mode: ModeSchema,
    paths: PathsSchema,
    record: RecordSchema.optional(),
  }),
  z.object({ type: z.literal("clipboard.cleared"), id: IdSchema, cleared: z.boolean() }),
  /** `busy`: another program holds the clipboard; `tooLarge`: it holds more than fdash takes. */
  z.object({
    type: z.literal("clipboard.failed"),
    id: IdSchema,
    reason: z.enum(["busy", "tooLarge", "failed"]),
  }),
  /** Somebody pastes the offer `offer`. */
  z.object({ type: z.literal("clipboard.list"), offer: IdSchema, request: RequestSchema }),
  /** The bytes of the item `item` of the list, from `from` on, as the stream `request`. */
  z.object({
    type: z.literal("clipboard.open"),
    offer: IdSchema,
    request: RequestSchema,
    item: ItemSchema,
    from: z.number().int().nonnegative(),
  }),
  /** The stream `request` is read no more. */
  z.object({ type: z.literal("clipboard.stop"), request: RequestSchema }),
  /** Nobody can paste the offer any more. */
  z.object({ type: z.literal("clipboard.released"), offer: IdSchema }),
]);
export type ClipboardLinkHelperMessage = z.infer<typeof ClipboardLinkHelperMessageSchema>;
