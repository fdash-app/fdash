import { DesktopOpenItemSchema, type DesktopOpenResult, type VfsPathDto } from "@fdash-app/contracts";
import type { ItemAnswer } from "../core/running-core.ts";
import type { SystemActions } from "./system-actions.ts";

export interface OpenItemDeps {
  readonly locate: (path: VfsPathDto) => Promise<ItemAnswer | undefined>;
  readonly system: SystemActions;
}

/** Why the core did not tell where the item is, as the page hears it. */
const REFUSALS = { gone: "gone", denied: "denied", unsupported: "unsupported", failed: "refused" } as const;

/**
 * Opens or shows the item a page names: the message is checked, the core tells the real path and the
 * system does the rest. The caller has checked who sent it.
 */
export async function openItem(deps: OpenItemDeps, message: unknown): Promise<DesktopOpenResult> {
  const asked = DesktopOpenItemSchema.safeParse(message);
  if (!asked.success) return { ok: false, error: "refused" };
  const answer = await deps.locate(asked.data.path);
  if (answer === undefined) return { ok: false, error: "refused" };
  if (answer.type === "item.refused") return { ok: false, error: REFUSALS[answer.reason] };
  // A folder is opened in fdash, never in the system's file manager.
  if (asked.data.how === "open" && answer.kind !== "file") return { ok: false, error: "unsupported" };
  const { osPath, kind, mayRun } = answer;
  const failed = await deps.system[asked.data.how]({ osPath, kind, mayRun });
  return failed === undefined ? { ok: true } : { ok: false, error: failed };
}
