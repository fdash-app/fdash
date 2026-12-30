import type { JobDto, VfsPathDto } from "@fdash-app/contracts";
import { parentOf } from "../commands/navigation.ts";
import { indexOfName, type Row } from "../listing/listing-view.ts";
import { type EntryNameDto, sameLocation, sameName } from "../workspace/tab-location.ts";
import type { PanelIndex } from "../workspace/workspace-state.ts";
import { isFinished } from "./job-list.ts";

/**
 * A job whose plan may name the entry to put the cursor on (`shows`), and where the user was when it started. New
 * folder and the plans of plugins go the same way.
 */
export interface ShownWait {
  readonly jobId: string;
  readonly panel: PanelIndex;
  readonly tabId: string;
  /** The tab's cursor then: a user who moved it since keeps it. */
  readonly cursor: EntryNameDto | null;
}

export type ShownStep =
  | { readonly kind: "wait"; readonly wait: ShownWait }
  | { readonly kind: "drop" }
  | { readonly kind: "show"; readonly name: EntryNameDto };

/** The tab of a wait as it is now; `rows` are `null` while it is not the one shown or its listing loads. */
export interface ShownTab {
  readonly location: VfsPathDto | null;
  readonly cursor: EntryNameDto | null;
  readonly rows: readonly Row[] | null;
}

/** What a wait does now, with the job and the tab as they are; `tab` is `undefined` once it is closed. */
export function shownStep(wait: ShownWait, job: JobDto | undefined, tab: ShownTab | undefined): ShownStep {
  const drop = { kind: "drop" } as const;
  if (tab === undefined || !isSameCursor(tab.cursor, wait.cursor)) return drop;
  const still = { kind: "wait", wait } as const;
  if (job === undefined || !isFinished(job)) return still;
  if (job.status !== "succeeded") return drop;
  // The plan of a task that runs without the preview is a job of its own.
  const next = job.result?.startedPlanId;
  if (next !== undefined) return { kind: "wait", wait: { ...wait, jobId: next } };
  const shows = job.plan?.shows;
  if (shows === undefined) return drop;
  const folder = parentOf(shows)?.location ?? null;
  const name = shows.segments.at(-1);
  if (name === undefined || folder === null || tab.location === null || !sameLocation(folder, tab.location))
    return drop;
  return tab.rows === null || indexOfName(tab.rows, name) === -1 ? still : { kind: "show", name };
}

function isSameCursor(a: EntryNameDto | null, b: EntryNameDto | null): boolean {
  return a === null || b === null ? a === b : sameName(a, b);
}
