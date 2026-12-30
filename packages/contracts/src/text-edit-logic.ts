/**
 * What the web app and the logic of the editable text tell each other (`rust/shared/text-edit-web`, WebAssembly, ADR-0061).
 * The Rust types are made from this; the bytes of files and the whole text go beside it. Places are units of UTF-16.
 */

import { z } from "zod";
import { TextEncodingSchema } from "./http/text-scans.ts";

const count = z.int().nonnegative();

/** One change of the bytes of a file: at `at`, as the step before left them, `went` bytes went and `came` came. */
export const TextEditStepSchema = z.object({
  number: z.int().positive(),
  at: count,
  went: count,
  came: z.base64(),
  kind: z.enum(["typed", "undo", "redo"]),
  /** What is undone at once: steps of one group that follow each other. */
  group: count,
  /** That of the text from this step on, when it is another one. */
  encoding: TextEncodingSchema.optional(),
});
export type TextEditStepDto = z.infer<typeof TextEditStepSchema>;

/** What the page did or got. Each is answered with `TextEditedSchema`. */
export const TextEditToldSchema = z.discriminatedUnion("tell", [
  /** The first one. The file as the steps begin from it goes beside it. */
  z.object({
    tell: z.literal("open"),
    encoding: TextEncodingSchema,
    /** The letters of the bytes from 0x80 on, of an encoding in which each has one byte. */
    upper: z.string().optional(),
    /** The number of the step that the file stands for, 0 when none was kept. */
    number: count,
    /** Those that were kept since. */
    steps: z.array(TextEditStepSchema),
  }),
  /** An input: the whole text after it goes beside it. */
  z.object({
    tell: z.literal("typed"),
    caret: count,
    /** The same number until the letters are done that are being composed. */
    composition: count.optional(),
  }),
  z.object({ tell: z.literal("undo") }),
  z.object({ tell: z.literal("redo") }),
  z.object({ tell: z.literal("toUtf8") }),
  /** The file on the disk has the text as it was after this step. */
  z.object({ tell: z.literal("saved"), number: count }),
  /** Asks for one step in the place of all since the file on the disk. */
  z.object({ tell: z.literal("oneStep") }),
  /** Another program wrote the file, which goes beside it, and the user keeps the text. The steps begin again with 1. */
  z.object({ tell: z.literal("keepOver") }),
]);
export type TextEditToldDto = z.infer<typeof TextEditToldSchema>;

export const TextLineEndSchema = z.enum(["lf", "crlf", "cr"]);
export type TextLineEndDto = z.infer<typeof TextLineEndSchema>;

/** The text after that. */
export const TextEditedSchema = z.object({
  /** What is to be kept of it. */
  steps: z.array(TextEditStepSchema),
  /** Where the cursor goes when the page has to show the text anew, as after an undo. */
  shown: z.object({ caret: count }).optional(),
  lastNumber: count,
  /** Whether it is another text than the file on the disk has. */
  isChanged: z.boolean(),
  canUndo: z.boolean(),
  canRedo: z.boolean(),
  encoding: TextEncodingSchema,
  /** Letters that this encoding lacks. They are in the text but in no step: a save would lose them. */
  lacking: z.array(z.string()),
  /** Written for a new line. */
  lineEnd: TextLineEndSchema,
  hasMixedLineEnds: z.boolean(),
  /** In bytes. */
  size: count,
  /** The SHA-256 of the file on the disk. */
  saved: z.string(),
});
export type TextEditedDto = z.infer<typeof TextEditedSchema>;
