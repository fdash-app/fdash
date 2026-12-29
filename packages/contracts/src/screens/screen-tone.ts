import { z } from "zod";

/**
 * What something means. Whoever draws it gives each tone a sign of its own beside the colour, as not everybody sees colours, and has the
 * sign read out. `quiet`, which has none: it needs nobody.
 */
export const ScreenToneSchema = z.enum(["info", "success", "warning", "error", "quiet"]);
export type ScreenTone = z.infer<typeof ScreenToneSchema>;
