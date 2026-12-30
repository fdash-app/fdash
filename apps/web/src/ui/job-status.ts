import type { JobDto } from "@fdash-app/contracts";
import type { PathStyle } from "@fdash-app/web-core";
import { isPartlyDone, jobNote, jobUndoKind } from "@fdash-app/web-core";
import type { TFunction } from "i18next";
import { errorText } from "../features/errors/error-text.ts";
import { jobName } from "../features/jobs/job-label-text.ts";

/** Whether a job command applies to a job now (the command registry, with `targetJobId`). */
export type JobCommandEnabled = (commandId: string, jobId: string) => boolean;

/** What an ended job left undone, e.g. "3 skipped" (web-core `jobNote`); `undefined`: nothing. */
export function noteText(t: TFunction, job: JobDto): string | undefined {
  const note = jobNote(job);
  return note === undefined ? undefined : t(note.labelKey, { count: note.count });
}

/** The state of a job that waits, with the plugin it waits for and why that does not run. */
export function waitingText(t: TFunction, status: string, { error }: JobDto): string {
  if (error === undefined) return status;
  return t("jobs.waitsWith", { status, message: errorText(t, { kind: "api", ...error }) });
}

/** A job's state in words, e.g. "Running", "Done, 3 skipped" or "Failed: disk full". */
export function statusText(t: TFunction, job: JobDto): string {
  if (job.status === "failed" && job.error !== undefined) {
    const message = errorText(t, { kind: "api", ...job.error });
    return t(job.retriedAs === undefined ? "jobs.failedWith" : "jobs.retriedWith", { message });
  }
  if (job.status === "failed" && job.retriedAs !== undefined) return t("jobs.retried");
  if (job.status === "interrupted" && job.notResumable !== undefined) return t("jobs.notResumable");
  if (job.status === "queued" && job.holdReason === "restart") return t("jobs.waitingForRestart");
  const status = t(`jobs.status.${job.status}`);
  if (job.status === "interrupted") return waitingText(t, status, job);
  const note = isPartlyDone(job) ? noteText(t, job) : undefined;
  return note === undefined ? status : t("jobs.statusNote", { status, note });
}

/** What the status line says when a job ended, e.g. `Done, 3 skipped: Copy "src" to /work/dst`. */
export function endedText(t: TFunction, paths: PathStyle, job: JobDto, jobs: readonly JobDto[]): string {
  const label = jobName(t, paths, job.label, jobUndoKind(job, jobs));
  if (isPartlyDone(job)) return t("jobs.ended.succeededPartly", { label, note: noteText(t, job) });
  if (job.status === "failed" && job.error === undefined) return t("jobs.ended.failedNoReason", { label });
  return t(`jobs.ended.${job.status}`, {
    label,
    message: job.error === undefined ? "" : errorText(t, { kind: "api", ...job.error }),
  });
}
