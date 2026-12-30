import { z } from "zod";
import { IdSchema, TimestampSchema, VfsPathSchema } from "../common.ts";
import { JobSchema } from "../jobs.ts";
import { PlanSchema } from "../plans.ts";
import { PLUGIN_ID_PATTERN } from "../plugins/manifest-contributions.ts";
import { TextEncodingSchema } from "./text-scans.ts";

/** The largest file of which fdash keeps the changes (ADR-0061). */
export const CHANGED_FILE_MAX_BYTES = 256 * 1024;
/** The largest text that steps may make of it. */
export const CHANGED_TEXT_MAX_BYTES = 512 * 1024;
/**
 * The most that the steps of one file may take, each with the bytes that came and `CHANGED_STEP_EXTRA_BYTES` more. Over that
 * the page puts one step in the place of all of them (`replaces`).
 */
export const CHANGED_STEPS_MAX_BYTES = 4 * 1024 * 1024;
export const CHANGED_STEP_EXTRA_BYTES = 64;
/** The most steps in one request; the rest go with the next one. */
export const MAX_STEPS_IN_REQUEST = 5_000;
/** Holds the longest text as one step, or that many short ones. */
export const CHANGED_FILE_BODY_LIMIT_BYTES = 2 * 1024 * 1024;

const PluginSchema = z.string().regex(PLUGIN_ID_PATTERN);
/** A place, a length or a number of a step. */
const CountSchema = z.int().nonnegative();
const DigestSchema = z.string().regex(/^[0-9a-f]{64}$/);

/**
 * One change of the bytes of the text: at `at` as the step before it left them, `went` bytes went and `came` came. The first step of a
 * file is one more than the number that its original stands for, 1 for one that was never saved.
 */
export const ChangedStepSchema = z.object({
  number: z.int().positive(),
  at: CountSchema,
  went: CountSchema,
  /** In base64; empty when nothing came. The length of the text limits it (`tooLarge`). */
  came: z.base64(),
  /** `undo` and `redo` are steps too: they say which bytes come back, and `group` is that of the steps they turn round. */
  kind: z.enum(["typed", "undo", "redo"]),
  /** What is undone at once: steps of one group that follow each other. */
  group: CountSchema,
  /**
   * That of the text from this step on, when it is another one than before. It belongs to the step, so that an undo of the change brings
   * back the encoding with the bytes.
   */
  encoding: TextEncodingSchema.optional(),
});

/** Who may change a kept file: the one view that has the claim. */
export const ChangedFileClaimSchema = z.object({
  /** What a request of this view has to name. A new claim makes the one before it worth nothing. */
  id: IdSchema,
  /** The id that the view gave itself. */
  view: IdSchema,
});

/** A changed file that fdash keeps for the user until it is saved or discarded. */
export const ChangedFileSchema = z.object({
  id: IdSchema,
  /** The file itself, also when it was opened through a link. */
  path: VfsPathSchema,
  /** The plugin whose editor began. */
  plugin: PluginSchema,
  /**
   * How an editor of text reads the original; the text has the encoding of the last step that names another. Without one the changes are
   * those of bytes, which nobody reads as text. fdash keeps it for the editor and does nothing by it.
   */
  encoding: TextEncodingSchema.optional(),
  /** What the steps begin from: the file as it was opened, or as it was saved last. */
  original: z.object({
    sha256: DigestSchema,
    size: CountSchema,
    /** The number of the last step that is in it; 0 when none is. */
    step: CountSchema,
  }),
  /** The number of the last step that is kept. */
  lastStep: CountSchema,
  /** The length of the text with all steps. */
  size: CountSchema,
  startedAt: TimestampSchema,
  /** When the last step came. */
  changedAt: TimestampSchema,
  claim: ChangedFileClaimSchema,
  /** A save that has not ended: the id of its job, or of its plan until the user confirms that. */
  saving: z.object({ id: IdSchema, upTo: CountSchema }).optional(),
});

export const ChangedFilesSchema = z.object({
  items: z.array(ChangedFileSchema),
  /** The ids of those that an open client shows now (`changedFiles.inUse`): somebody may be typing there. */
  inUse: z.array(IdSchema),
});

const StepsSchema = z.array(ChangedStepSchema).max(MAX_STEPS_IN_REQUEST);

/** `POST /changed-files`: the first steps of a file. */
export const KeepChangedFileRequestSchema = z.object({
  path: VfsPathSchema,
  plugin: PluginSchema,
  view: IdSchema,
  /** Of the file as the page has it, which the steps begin from. */
  original: DigestSchema,
  /** That of the original; without one its bytes are not read as text. */
  encoding: TextEncodingSchema.optional(),
  steps: StepsSchema.min(1),
  /**
   * The kept file that this one takes the place of, in one go: a text that stays although somebody else changed the file ("Keep my text"),
   * or one step instead of too many. `original` may then be that of the replaced one, too.
   */
  replaces: z.object({ id: IdSchema, claim: IdSchema }).optional(),
});

/** `GET /changed-files/:id`: everything but the original, which is large. */
export const ChangedFileContentSchema = z.object({
  file: ChangedFileSchema,
  steps: z.array(ChangedStepSchema),
});

export const ClaimChangedFileRequestSchema = z.object({ view: IdSchema });

export const AddChangedStepsRequestSchema = z.object({
  claim: IdSchema,
  steps: StepsSchema.min(1),
});
export const ChangedStepsAddedSchema = z.object({ lastStep: CountSchema });

export const SaveChangedFileRequestSchema = z.object({
  claim: IdSchema,
  /** The last step to save. What was typed after it stays unsaved. */
  lastStep: CountSchema,
  /**
   * That of the text up to this step as the page shows it. When fdash keeps another one it writes nothing (`textDiffers`), so that no
   * mistake in between gets into the file. A page that has no text at hand leaves it out.
   */
  sha256: DigestSchema.optional(),
  /** The plugin on whose screen the user saves. */
  plugin: PluginSchema,
  /** Without the preview, if the plugin may (`permissions.changes`) and nothing needs a decision. */
  directly: z.boolean(),
});

/**
 * What became of a save: a job runs, a plan waits for the user (submitted with `POST /jobs`, discarded with `DELETE /plans/:id`), or the
 * file had these bytes already and it is over. How a job ended is told by the event `changedFile.changed`.
 */
export const SaveChangedFileResponseSchema = z.discriminatedUnion("type", [
  z.object({ type: z.literal("job"), job: JobSchema }),
  z.object({ type: z.literal("plan"), plan: PlanSchema }),
  z.object({ type: z.literal("saved") }),
]);

/**
 * Without `claim` it is discarded whoever has it, as the list of unsaved changes does. `lastStep`: only when it is still the last one, for
 * who discards what somebody else typed and has seen it until there. Otherwise `CONFLICT` with `details.reason` `claimed`.
 */
export const DiscardChangedFileQuery = z.object({
  claim: IdSchema.optional(),
  lastStep: z
    .string()
    .regex(/^(?:0|[1-9][0-9]{0,15})$/)
    .optional(),
});

/**
 * Why nothing was saved; the text is kept.
 *
 * - `changed`: the file is not the one that was opened, `gone`: it is not there (the next save writes it again).
 * - `readOnly`: it may not be written, `inUse`: another program holds it, `noSpace`: the disk is full.
 * - `cancelled`: by the user, `interrupted`: fdash stopped meanwhile, `failed`: see the job.
 */
export const NotSavedReasonSchema = z.enum([
  "changed",
  "gone",
  "readOnly",
  "inUse",
  "noSpace",
  "cancelled",
  "interrupted",
  "failed",
]);

/** The event `changedFile.changed`: what is kept of a file now, and what happened to it. Never a part of its text. */
export const ChangedFileEventSchema = z.object({
  file: ChangedFileSchema,
  /** A save ended well: the last step that is in the file on the disk. */
  savedUpTo: CountSchema.optional(),
  notSaved: z.object({ id: IdSchema, upTo: CountSchema, reason: NotSavedReasonSchema }).optional(),
  /** Nothing is kept any more: all is saved, the user discarded it, another took its place, or nobody came back for it. */
  ended: z.enum(["saved", "discarded", "replaced", "expired"]).optional(),
});

export type ChangedStepDto = z.infer<typeof ChangedStepSchema>;
export type ChangedFileDto = z.infer<typeof ChangedFileSchema>;
export type ChangedFileContentDto = z.infer<typeof ChangedFileContentSchema>;
export type SaveChangedFileResponseDto = z.infer<typeof SaveChangedFileResponseSchema>;
export type NotSavedReasonDto = z.infer<typeof NotSavedReasonSchema>;
export type ChangedFileEventDto = z.infer<typeof ChangedFileEventSchema>;
