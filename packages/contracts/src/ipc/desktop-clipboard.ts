import { z } from "zod";
import { VfsPathSchema } from "../common.ts";
import { MAX_PLAN_SOURCES } from "../plans.ts";

/**
 * What the page of the desktop app asks of the system's clipboard (`window.fdashDesktop.clipboard`, ADR-0063).
 * It names items by their `VfsPath` alone: the main process translates, and no path of the system reaches it.
 */

const SourcesSchema = z.array(VfsPathSchema).min(1).max(MAX_PLAN_SOURCES);
const ModeSchema = z.enum(["copy", "cut"]);
/** The state of the system's clipboard at a read; given back with `pasted`. */
const TokenSchema = z.number().int().min(0).max(0xffff_ffff);
const CountSchema = z.number().int().min(0).max(MAX_PLAN_SOURCES);

export const DesktopClipboardAskSchema = z.discriminatedUnion("type", [
  z.strictObject({ type: z.literal("write"), mode: ModeSchema, sources: SourcesSchema }),
  z.strictObject({ type: z.literal("read") }),
  /** What a read gave was pasted: `accepted`, when the core took the job. A cut is used up only then. */
  z.strictObject({ type: z.literal("pasted"), token: TokenSchema, accepted: z.boolean() }),
]);
export type DesktopClipboardAsk = z.infer<typeof DesktopClipboardAskSchema>;

/** `busy`: another program holds the clipboard; `tooLarge`: more than fdash takes; `refused`: not asked by the app's page. */
const ProblemSchema = z.enum(["busy", "tooLarge", "failed", "refused"]);
export type DesktopClipboardProblem = z.infer<typeof ProblemSchema>;

/** The answer to `write`; `onlyHere`: items with no path of the system, which only fdash can paste. */
export const DesktopClipboardWrittenSchema = z.discriminatedUnion("type", [
  z.object({ type: z.literal("written"), onlyHere: CountSchema }),
  z.object({ type: z.literal("problem"), reason: ProblemSchema }),
]);
export type DesktopClipboardWritten = z.infer<typeof DesktopClipboardWrittenSchema>;

/** The answer to `read`. */
export const DesktopClipboardReadSchema = z.discriminatedUnion("type", [
  z.object({ type: z.literal("files"), mode: ModeSchema, sources: SourcesSchema, token: TokenSchema }),
  /** `empty`: no files; `pasting`: these were cut and are being pasted already. */
  z.object({ type: z.literal("nothing"), reason: z.enum(["empty", "pasting"]) }),
  /** Some are no items of fdash, so none is pasted: how many for each reason. */
  z.object({
    type: z.literal("notItems"),
    outside: CountSchema,
    gone: CountSchema,
    denied: CountSchema,
    unsupported: CountSchema,
    failed: CountSchema,
  }),
  z.object({ type: z.literal("problem"), reason: ProblemSchema }),
]);
export type DesktopClipboardRead = z.infer<typeof DesktopClipboardReadSchema>;

/**
 * The record of fdash's own that the main process writes beside the paths (ADR-0063): the items as fdash names
 * them, those without a path of the system too. `run` is made anew at each start of the core; a record of another
 * run is not read, as its roots may be others.
 */
export const ClipboardRecordSchema = z.strictObject({
  run: z.string().min(1).max(64),
  sources: SourcesSchema,
});
export type ClipboardRecord = z.infer<typeof ClipboardRecordSchema>;
