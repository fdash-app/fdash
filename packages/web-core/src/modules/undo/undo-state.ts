import type { JobDto } from "@fdash-app/contracts";
import { isActiveJob } from "../../jobs/job-list.ts";

/**
 * What became of a job, by the undos in the list: one is at work, all of it went back, or only a part. A job whose undo
 * was itself undone is as it was before.
 */
export type UndoState = "running" | "undone" | "partly";

/** By the list they were read from, which is never changed in place: every row of up to 500 jobs asks. */
const known = new WeakMap<readonly JobDto[], ReadonlyMap<string, UndoState>>();

export function undoStateOf(job: JobDto, jobs: readonly JobDto[]): UndoState | undefined {
  let states = known.get(jobs);
  if (states === undefined) {
    states = undoStates(jobs);
    known.set(jobs, states);
  }
  return states.get(job.id);
}

/** Whether Undo applies to the job: it did something that may go back, and no undo of it is at work or done. */
export function canUndo(job: JobDto, jobs: readonly JobDto[]): boolean {
  if (job.undoable !== true) return false;
  const state = undoStateOf(job, jobs);
  return state !== "running" && state !== "undone";
}

function undoStates(jobs: readonly JobDto[]): ReadonlyMap<string, UndoState> {
  const states = new Map<string, UndoState>();
  // The newest first: whether an undo still counts depends only on jobs that came after it.
  const undos = jobs.filter((job) => job.undoes !== undefined).sort((a, b) => b.createdAt - a.createdAt);
  for (const undo of undos) {
    const state = effectOf(undo, states.get(undo.id));
    if (undo.undoes === undefined || state === undefined) continue;
    const before = states.get(undo.undoes);
    if (before === undefined || RANK[state] > RANK[before]) states.set(undo.undoes, state);
  }
  return states;
}

const RANK: Readonly<Record<UndoState, number>> = { partly: 0, undone: 1, running: 2 };

/** What an undo did to the job it takes back, `own` being what became of the undo itself. */
function effectOf(undo: JobDto, own: UndoState | undefined): UndoState | undefined {
  if (isActiveJob(undo)) return "running";
  if (own === "undone") return undefined;
  if (undo.status === "succeeded") {
    const leftSome = undo.undoesPartly === true || (undo.result?.itemsSkipped ?? 0) > 0;
    return own === "partly" || leftSome ? "partly" : "undone";
  }
  return undo.status !== "draft" && undo.progress.itemsDone > 0 ? "partly" : undefined;
}
