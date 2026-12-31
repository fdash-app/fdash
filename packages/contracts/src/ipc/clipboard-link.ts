import { z } from "zod";
import { MAX_PLAN_SOURCES } from "../plans.ts";

/**
 * The link between the desktop app and its clipboard helper (ADR-0063): the frames of `link-frames.ts` over the
 * helper's stdin and stdout, JSON messages only. The app asks, the helper answers each question once, with its id.
 */

/** The most UTF-16 units, at most, that fdash's own record of the clipboard has. */
export const CLIPBOARD_RECORD_MAX_LENGTH = 8 * 1024 * 1024;

const IdSchema = z.number().int().nonnegative();
/** The state of the system's clipboard: it changes with every write by any program. */
const TokenSchema = z.number().int().min(0).max(0xffff_ffff);
const ModeSchema = z.enum(["copy", "cut"]);
const PathsSchema = z.array(z.string().min(1).max(32_767)).max(MAX_PLAN_SOURCES);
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
]);
export type ClipboardLinkHelperMessage = z.infer<typeof ClipboardLinkHelperMessageSchema>;
