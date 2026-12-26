import { formatPathText, type JobDto, type PlanDto, type VfsPathDto } from "@fdash-app/contracts";

/** What an undo took back: `total` is known only when each of its steps answers one step of its job. */
export interface UndoOutcome {
  readonly done: number;
  readonly total?: number;
}

type Operation = PlanDto["operations"][number];

/**
 * By the plan of the undo and the one it takes back, which are never changed in place: a row asks at every draw, and a
 * plan may have 50,000 steps.
 */
const known = new WeakMap<
  PlanDto,
  { readonly of: PlanDto | undefined; readonly total: number | undefined }
>();

/** What a finished undo did; `undefined` for any other job. */
export function undoOutcome(job: JobDto, jobs: readonly JobDto[]): UndoOutcome | undefined {
  if (job.undoes === undefined || job.status !== "succeeded" || job.plan === undefined) return undefined;
  const done = Math.max(0, job.plan.operations.length - (job.result?.itemsSkipped ?? 0));
  const total = totalOf(job.plan, jobs.find(({ id }) => id === job.undoes)?.plan);
  return total === undefined || total === done ? { done } : { done, total };
}

function totalOf(plan: PlanDto, of: PlanDto | undefined): number | undefined {
  const before = known.get(plan);
  if (before !== undefined && before.of === of) return before.total;
  const total = of !== undefined && answersEach(plan, of) ? of.operations.length : undefined;
  known.set(plan, { of, total });
  return total;
}

/** Whether each step takes back a whole step of the job, so that both are counted in the same items. */
function answersEach(undo: PlanDto, of: PlanDto): boolean {
  const places = of.operations.map(placeBefore);
  const before = new Set(places);
  if (before.size !== places.length) return false;
  const answered = new Set(undo.operations.map(placeAfter));
  return answered.size === undo.operations.length && [...answered].every((place) => before.has(place));
}

/** Where the item of a step was before it, or that the step made it. */
function placeBefore(operation: Operation): string {
  switch (operation.type) {
    case "move":
    case "copy":
      return `${operation.type === "move" ? "at" : "copy"} ${formatPathText(operation.from)}`;
    case "rename":
    case "delete":
      return `at ${formatPathText(operation.path)}`;
    case "mkdir":
    case "writeFile":
      return `made ${formatPathText(operation.path)}`;
    case "pluginOperation":
      return `plugin ${operation.declaredOutputs.map(formatPathText).join(" ")}`;
  }
}

/** The same of a step that takes one back: where it brings the item, or what it removes. */
function placeAfter(operation: Operation): string {
  switch (operation.type) {
    case "move":
      return `at ${formatPathText(operation.to)}`;
    case "rename":
      return `at ${formatPathText(renamed(operation.path, operation.newName))}`;
    case "delete":
      return `made ${formatPathText(operation.path)}`;
    case "mkdir":
      return `at ${formatPathText(operation.path)}`;
    // Nothing of these takes a step back.
    case "copy":
    case "writeFile":
    case "pluginOperation":
      return "";
  }
}

function renamed(path: VfsPathDto, newName: VfsPathDto["segments"][number]): VfsPathDto {
  return { ...path, segments: [...path.segments.slice(0, -1), newName] };
}
