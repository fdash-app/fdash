import { z } from "zod";
import { VfsPathSchema } from "../../common.ts";
import { PlanSchema } from "../../plans.ts";

/** Most items named in one preview; `leftOutCount` counts them all. */
export const MAX_LEFT_OUT = 1000;

/** Most operations of one undo. A larger job is refused with the reason `tooLarge`. */
export const MAX_UNDO_OPERATIONS = 50_000;

/**
 * Something the job did that an undo leaves as it is. `reason` is one of these today, and any text later, which a
 * client shows as `uncertain`:
 *
 * - `gone`: the item is not where the job left it.
 * - `changed`: the file changed since.
 * - `folderChanged`: something in the folder did.
 * - `nameTaken`: another item has its old name.
 * - `uncertain`: nothing proves that it is still the same item.
 * - `replacedFile`: a written file that replaced another one, which cannot come back.
 * - `notEmpty`: a folder the job made that holds something else by now.
 * - `copied`, `edited`, `deleted`, `pluginFile`: what the job did is never taken back.
 * - `rootReadOnly`, `rootGone`: its place cannot be changed, or is not there.
 */
export const LeftOutSchema = z.object({
  /** Where the item is, or was last. */
  path: VfsPathSchema,
  /** Where it would go back to. */
  to: VfsPathSchema.optional(),
  reason: z.string().min(1),
});

/** What an undo would do (API 6.4.0). Nothing has changed on any disk; `POST /jobs` with the plan's id starts it. */
export const UndoPreviewSchema = z.object({
  /** Absent when nothing can go back. */
  plan: PlanSchema.optional(),
  /** Indexes of operations of `plan` whose item replaced another one when the job moved it: that one stays lost. */
  lostOthers: z.array(z.int().nonnegative()),
  leftOut: z.array(LeftOutSchema).max(MAX_LEFT_OUT),
  leftOutCount: z.int().nonnegative(),
  /**
   * The folders that go back whole hold more items than a preview looks at, so one of them may stay all the same: the
   * undo looks at every item right before.
   */
  stoppedEarly: z.literal(true).optional(),
});

export type LeftOutDto = z.infer<typeof LeftOutSchema>;
export type UndoPreviewDto = z.infer<typeof UndoPreviewSchema>;
