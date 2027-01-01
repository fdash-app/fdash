import { z } from "zod";
import { VfsPathSchema } from "../common.ts";
import { DirectoryListingSchema, EntrySchema } from "../entries.ts";

/** An entry as the plugin API gives it to a page: of a symlink it says only where it leads, of a shortcut nothing. */
export const PageEntrySchema = EntrySchema.omit({ shortcut: true }).extend({
  symlink: z.object({ target: VfsPathSchema.optional() }).optional(),
});

/** A listing as the plugin API gives it to a page. */
export const PageListingSchema = DirectoryListingSchema.extend({ entries: z.array(PageEntrySchema) });
