import { z } from "zod";
import { VfsPathSchema } from "../common.ts";

/**
 * What the page of the desktop app asks of its main process to open a file in the system's program or
 * to show an item in the file manager (`window.fdashDesktop.openItem`, ADR-0062). The page names the
 * item by its `VfsPath`; the real path stays between the main process and the core.
 */
export const DesktopOpenItemSchema = z.strictObject({
  path: VfsPathSchema,
  how: z.enum(["open", "reveal"]),
});
export type DesktopOpenItem = z.infer<typeof DesktopOpenItemSchema>;

/**
 * Why nothing was opened: the item is not there any more, access to it is refused, it has no path the
 * system could take (in an archive, a name that is no text, a link out of its root), the system has no
 * default program for it, or the system refused.
 */
export const DesktopOpenErrorSchema = z.enum([
  "gone",
  "denied",
  "unsupported",
  "noDefaultProgram",
  "refused",
]);
export type DesktopOpenError = z.infer<typeof DesktopOpenErrorSchema>;

export const DesktopOpenResultSchema = z.discriminatedUnion("ok", [
  z.strictObject({ ok: z.literal(true) }),
  z.strictObject({ ok: z.literal(false), error: DesktopOpenErrorSchema }),
]);
export type DesktopOpenResult = z.infer<typeof DesktopOpenResultSchema>;
