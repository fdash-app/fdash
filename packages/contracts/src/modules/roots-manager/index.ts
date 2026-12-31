/**
 * The manager of locations, that is folders and disks (ADR-0031, ADR-0032): the per-user data of its module, one record per root
 * that the user hid or named. Removing the module: see web-core's `modules/roots-manager/index.ts`.
 */
import { z } from "zod";
import { RootIdSchema } from "../../common.ts";
import { defineUserData } from "../../user-data/define-user-data.ts";

/** Most roots a user keeps a record of; records of roots that are gone stay. */
export const MAX_ROOT_CHOICES = 1000;

/** The longest name a user gives a root, in characters. */
export const MAX_ROOT_NAME_LENGTH = 100;

/** What the user chose for one root, by its id. A root without a record is shown with its own name. */
export const RootChoiceSchema = z.strictObject({
  rootId: RootIdSchema,
  /** Left out of the choice of roots; nothing is disconnected. */
  hidden: z.boolean().optional(),
  /** The user's own name, shown instead of the configured one. */
  name: z.string().min(1).max(MAX_ROOT_NAME_LENGTH).optional(),
});

export type RootChoiceDto = z.infer<typeof RootChoiceSchema>;

/** `users/<userId>/roots-manager.json`. */
export const ROOT_CHOICES_DATA = defineUserData({
  key: "roots-manager",
  shape: "document",
  schema: z.array(RootChoiceSchema).max(MAX_ROOT_CHOICES),
  schemaVersion: 1,
  limits: {},
  empty: [],
});
