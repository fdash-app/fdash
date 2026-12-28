import { z } from "zod";

/** The most that one screen of a plugin remembers for a user on one kind of device, as JSON text in bytes. */
export const REMEMBERED_MAX_BYTES = 16 * 1024;

/** `PATCH /plugins/:id/screens/:screenId/remembered`: the values to change, by their names; the others stay. */
export const RememberOnScreenRequestSchema = z.object({
  values: z.record(z.string().min(1).max(200), z.json()),
});

/** `GET /plugins/:id/remembered`: which screens of the plugin remember something for the user, and on which kind of device. */
export const RememberedScreensSchema = z.object({
  items: z.array(z.object({ screenId: z.string().min(1), device: z.enum(["computer", "phone"]) })),
});

export type RememberedScreensDto = z.infer<typeof RememberedScreensSchema>;
