import { z } from "zod";

/** Names an element within its screen. */
export const ScreenElementIdSchema = z.string().min(1).max(1_000);
