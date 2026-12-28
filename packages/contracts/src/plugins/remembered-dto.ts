import { z } from "zod";
import { checkJson, type JsonValue } from "./checked-json.ts";

/** The most that one screen of a plugin remembers for a user on one kind of device, as JSON text in bytes. */
export const REMEMBERED_MAX_BYTES = 16 * 1024;

const NameSchema = z.string().min(1).max(200);

/**
 * `PATCH /plugins/:id/screens/:screenId/remembered`: the values to change, by their names. The others that are in `names` stay, and
 * what is stored under a name that is not goes.
 */
export const RememberOnScreenRequestSchema = z.object({
  values: z.record(NameSchema, z.json()),
  names: z.array(NameSchema),
});

type Values = Readonly<Record<string, JsonValue>>;

/** What the core stores after such a request, for whoever stands for the core; or why it refuses it. */
export function rememberedAfter(
  before: Values,
  {
    values,
    names,
  }: { readonly values: Readonly<Record<string, unknown>>; readonly names: readonly string[] },
): { readonly ok: true; readonly value: Values } | { readonly ok: false; readonly problem: string } {
  const all = Object.entries({ ...before, ...values }).filter(([name]) => names.includes(name));
  const checked = checkJson(Object.fromEntries(all), {
    maxBytes: REMEMBERED_MAX_BYTES,
    name: "What the screen remembers",
  });
  return checked.ok ? { ok: true, value: checked.value as Values } : checked;
}

/** `GET /plugins/:id/remembered`: which screens of the plugin remember something for the user, and on which kind of device. */
export const RememberedScreensSchema = z.object({
  items: z.array(z.object({ screenId: z.string().min(1), device: z.enum(["computer", "phone"]) })),
});

export type RememberedScreensDto = z.infer<typeof RememberedScreensSchema>;
