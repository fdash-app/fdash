/**
 * The clipboard of the core (brief 11.5, MiXplorer style): Copy and Cut create a draft job on the
 * server, which replaces the earlier one, so a clipboard survives reloads and shows on every device.
 * The draft waits with the jobs ("Not started", with Start and "Discard"; owner decisions 2026-12-20
 * and 2026-12-21); this reads it from the user's job list (kept current by events).
 */
import type { JobDto, VfsPathDto } from "@fdash-app/contracts";
import type { ClipboardActions, ClipboardMode } from "./clipboard-actions.ts";

/** The calls to the core that the drafts need. */
export interface DraftCalls {
  /** Creates a draft holding `sources`, in place of the earlier one. */
  readonly create: (mode: ClipboardMode, sources: readonly VfsPathDto[]) => void | Promise<void>;
  /** Pastes a draft into `targetDir` (the draft becomes the job: a paste uses it up). */
  readonly paste: (jobId: string, targetDir: VfsPathDto) => void | Promise<void>;
  readonly discard: (jobId: string) => void | Promise<void>;
}

/** The newest clipboard draft; a plugin's waiting job (`planTemplate`) is no clipboard. */
function newestDraft(jobs: readonly JobDto[]): JobDto | undefined {
  const drafts = jobs.filter((job) => job.status === "draft" && job.draft?.kind === "transfer");
  return drafts.sort((a, b) => b.createdAt - a.createdAt || (a.id < b.id ? -1 : 1))[0];
}

export function draftClipboard(jobs: readonly JobDto[], calls: DraftCalls): ClipboardActions {
  const draft = newestDraft(jobs);
  return {
    copy: (sources) => calls.create("copy", sources),
    cut: (sources) => calls.create("cut", sources),
    canPaste: draft !== undefined,
    paste: (targetDir) => (draft === undefined ? undefined : calls.paste(draft.id, targetDir)),
    canClear: draft !== undefined,
    clear: () => (draft === undefined ? undefined : calls.discard(draft.id)),
  };
}
