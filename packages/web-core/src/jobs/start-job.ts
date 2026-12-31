/**
 * The buttons of a job waiting for Start (owner decisions 2026-12-21, ADR-0027): "Start", the
 * primary icon button of its chip, row and card, and "Discard", the X. Both act on the job the
 * button belongs to (`targetJobId`) and on every kind of waiting job alike (`waiting-jobs.ts`):
 * Start runs it into the folder of the active tab (`POST /jobs/drafts/:id/start`; a clipboard
 * draft asks about conflicts there, a plugin's job uses its own policy), Discard removes it like
 * any job.
 */

import type { VfsPathDto } from "@fdash-app/contracts";
import type { Command } from "../commands/command-registry.ts";
import type { FileContext } from "../commands/file-commands.ts";
import { writableActiveFolder } from "../targets/writable-location.ts";
import type { JobsContext } from "./job-commands.ts";
import { isWaitingJob } from "./waiting-jobs.ts";

export interface WaitingJobContext
  extends FileContext,
    Pick<JobsContext, "jobs" | "targetJobId" | "runJobAction"> {
  /** Starts a job waiting for Start, of any kind, into `targetDir` (ADR-0027). */
  readonly startWaitingJob: (jobId: string, targetDir: VfsPathDto) => void | Promise<void>;
}

export const START_JOB_COMMAND: Command<WaitingJobContext> = {
  id: "job.start",
  titleKey: "commands.job.start",
  icon: "start",
  isEnabled: (context) =>
    isWaitingJob(context.jobs, context.targetJobId) && writableActiveFolder(context) !== null,
  run: async (context) => {
    const targetDir = writableActiveFolder(context);
    const { targetJobId } = context;
    if (targetJobId !== undefined && isWaitingJob(context.jobs, targetJobId) && targetDir !== null)
      await context.startWaitingJob(targetJobId, targetDir);
  },
};

export const DISCARD_JOB_COMMAND: Command<WaitingJobContext> = {
  id: "job.discard",
  titleKey: "commands.job.discard",
  icon: "discard",
  isEnabled: (context) => isWaitingJob(context.jobs, context.targetJobId),
  run: async (context) => {
    const { targetJobId } = context;
    if (targetJobId !== undefined && isWaitingJob(context.jobs, targetJobId))
      context.runJobAction(targetJobId, "discard");
  },
};

/** The buttons of a waiting job's row and card, in order: Start, then Discard (X). */
export const WAITING_JOB_COMMAND_IDS = ["job.start", "job.discard"] as const;
