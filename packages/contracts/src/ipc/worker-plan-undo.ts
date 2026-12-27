import { z } from "zod";
import { IdSchema } from "../common.ts";
import { Sha256Schema } from "./worker-written-files.ts";

/** What an item looked like at one moment (domain `ItemMark`). */
export const ItemMarkSchema = z.object({
  kind: z.enum(["file", "directory", "symlink", "other"]),
  size: z.number().nonnegative().optional(),
  mtimeMs: z.number(),
  identity: z.string().optional(),
  born: z.string().optional(),
  bornUncertain: z.literal(true).optional(),
});

/** The finished job a plan takes back (domain `PlanUndo`, ADR-0055), with one guard for each operation. */
export const WorkerPlanUndoSchema = z.object({
  jobId: IdSchema,
  /** Something that may still go back is not in the plan; only the list of jobs needs it, not the worker. */
  partial: z.literal(true).optional(),
  guards: z.array(
    z.object({
      /** What the operation has to find; absent for a folder that the undo itself makes. */
      mark: ItemMarkSchema.optional(),
      onlyRename: z.literal(true).optional(),
      /** Of what the job wrote into a file that is removed. */
      sha256: Sha256Schema.optional(),
      /** Of a folder: when the job had put it there. */
      until: z.number().optional(),
    }),
  ),
  /** What the job itself changed after that in such folders. */
  own: z.array(ItemMarkSchema),
});
