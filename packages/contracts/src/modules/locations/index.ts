/**
 * Locations (ADR-0031, ADR-0032, ADR-0064): the per-user data of its module, one record per place in the storage that
 * the user named, hid or added. Removing the module: see web-core's `modules/locations/index.ts`.
 */
import { z } from "zod";
import { VfsPathSchema } from "../../common.ts";
import { defineUserData } from "../../user-data/define-user-data.ts";

/** Most records a user keeps; those about storage that is gone stay. */
export const MAX_LOCATIONS = 1000;

/** The longest name a user gives a location, in characters. */
export const MAX_LOCATION_NAME_LENGTH = 100;

/**
 * What the user says about one place. A record whose path is a root is about that storage; any other is a folder
 * that the user added. Storage without a record is shown under its own name.
 */
export const LocationRecordSchema = z.strictObject({
  path: VfsPathSchema,
  /** The user's own name, shown instead of its own. */
  name: z.string().min(1).max(MAX_LOCATION_NAME_LENGTH).optional(),
  /** Left out of what is offered; nothing is disconnected. */
  hidden: z.boolean().optional(),
});

export type LocationRecordDto = z.infer<typeof LocationRecordSchema>;

/** `users/<userId>/locations.json`. */
export const LOCATIONS_DATA = defineUserData({
  key: "locations",
  shape: "document",
  schema: z.array(LocationRecordSchema).max(MAX_LOCATIONS),
  schemaVersion: 1,
  limits: {},
  empty: [],
});
