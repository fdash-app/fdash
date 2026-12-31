/**
 * The clipboard (brief 11.5, MiXplorer style): Copy and Cut create a draft job on the server, which
 * replaces the earlier one, so a
 * clipboard survives reloads and shows on every device. The drafts wait with the jobs ("Not
 * started", with Start and "Discard"; owner decisions 2026-12-20 and 2026-12-21); this module reads them from
 * the user's job list (kept current by events) and decides what the commands offer.
 */
import type { JobDto, JobLabelDto, VfsPathDto } from "@fdash-app/contracts";

export type DraftMode = "copy" | "cut";

/** A pending clipboard: a draft job and what it holds. */
export interface ClipboardDraft {
  readonly jobId: string;
  readonly mode: DraftMode;
  readonly sources: readonly VfsPathDto[];
  /** What it holds, as the core describes it (rendered by `job-label.ts`). */
  readonly label: JobLabelDto;
  readonly createdAt: number;
}

/** The pending drafts, newest first (one, as a new clipboard replaces the last; Paste takes the first). */
export function clipboardDrafts(jobs: readonly JobDto[]): readonly ClipboardDraft[] {
  const drafts: ClipboardDraft[] = [];
  for (const job of jobs) {
    // Only clipboard drafts: a plugin's waiting job (`planTemplate`) is no clipboard.
    if (job.status !== "draft" || job.draft?.kind !== "transfer") continue;
    drafts.push({
      jobId: job.id,
      mode: job.draft.mode,
      sources: job.draft.sources,
      label: job.label,
      createdAt: job.createdAt,
    });
  }
  return drafts.sort((a, b) => b.createdAt - a.createdAt || (a.jobId < b.jobId ? -1 : 1));
}

/** The draft a paste or clear acts on: the one a draft card's button names, else the newest (Ctrl+V). */
export function draftToUse(
  drafts: readonly ClipboardDraft[],
  targetJobId?: string,
): ClipboardDraft | undefined {
  if (targetJobId !== undefined) return drafts.find((draft) => draft.jobId === targetJobId);
  return drafts[0];
}
