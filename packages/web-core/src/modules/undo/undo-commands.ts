/**
 * Undo of one job (its chip, row or card, or the focused row of the jobs list) and of the last one (`Ctrl+Z`). Both only
 * open the preview: nothing changes before the user confirms it.
 */
import type { JobDto } from "@fdash-app/contracts";
import type { BrowseContext } from "../../commands/browse-context.ts";
import type { Command } from "../../commands/command-registry.ts";
import { canUndo, undoStateOf } from "./undo-state.ts";

/** What the commands need from the app's half of the module. */
export interface UndoControls {
  /** The user's jobs as the app knows them now. */
  readonly jobs: () => readonly JobDto[];
  /** Asks the core what would go back and shows it. `passed`: `LastJob.passed`. */
  readonly preview: (job: JobDto, passed?: JobDto) => void;
}

/** A command on one job: the tile's or card's job, else the row with the focus. */
export type UndoContext = BrowseContext & {
  readonly targetJobId?: string;
  readonly focusedJobId?: string | undefined;
};

/** What `Ctrl+Z` offers. */
interface LastJob {
  readonly job: JobDto;
  /** A job that ended after it and cannot be undone: the last thing the user sees done, so the preview names it. */
  readonly passed?: JobDto;
}

/**
 * The job that ended last and can be undone. Undos are left out, or a second `Ctrl+Z` would bring back what the first
 * one took back instead of going one job further. So is a job of which a part went back: what stayed may stay for good,
 * and its own row offers it.
 */
export function lastUndoable(jobs: readonly JobDto[]): LastJob | undefined {
  const untouched = jobs.filter((job) => job.undoes === undefined && undoStateOf(job, jobs) === undefined);
  const job = newest(untouched.filter((each) => canUndo(each, jobs)));
  if (job === undefined) return undefined;
  const passed = newest(untouched.filter((each) => leftSomething(each) && endedAt(each) > endedAt(job)));
  return passed === undefined ? { job } : { job, passed };
}

const endedAt = (job: JobDto) => job.finishedAt ?? job.createdAt;

function newest(jobs: readonly JobDto[]): JobDto | undefined {
  return jobs.reduce<JobDto | undefined>(
    (last, job) => (last === undefined || endedAt(job) > endedAt(last) ? job : last),
    undefined,
  );
}

/** Whether the job ended and changed files. One that was retried did not end there: its retry did. */
function leftSomething(job: JobDto): boolean {
  if (job.retriedAs !== undefined || (job.kind !== "plan" && job.kind !== "upload")) return false;
  const wasCutOff = job.status === "failed" || job.status === "cancelled";
  return job.status === "succeeded" || (wasCutOff && job.progress.itemsDone > 0);
}

/** The module's commands (`commands` of `UNDO_MODULE`). */
export function undoCommands(controls: UndoControls): readonly Command<UndoContext>[] {
  const target = (context: UndoContext): LastJob | undefined => {
    const id = context.targetJobId ?? context.focusedJobId;
    const jobs = controls.jobs();
    const job = jobs.find((each) => each.id === id && canUndo(each, jobs));
    return job && { job };
  };
  // On a row of the jobs list the key means that job, never another one that the user is not looking at.
  const last = (context: UndoContext) =>
    context.focusedJobId === undefined ? lastUndoable(controls.jobs()) : target(context);
  const onJob = (
    id: string,
    titleKey: string,
    find: (context: UndoContext) => LastJob | undefined,
  ): Command<UndoContext> => ({
    id,
    titleKey,
    icon: "undo",
    isEnabled: (context) => find(context) !== undefined,
    run: (context) => {
      const found = find(context);
      if (found !== undefined) controls.preview(found.job, found.passed);
    },
  });
  return [
    onJob("job.undo", "commands.job.undo", target),
    onJob("job.undoLast", "commands.job.undoLast", last),
  ];
}
