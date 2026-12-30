/**
 * The files before and after one in the list the user sees, for a viewer that steps through them (frame call
 * `viewer.neighbours`): the order, the hidden files and the narrowing are the list's own, never a second rule.
 */
import { type FrameNeighbours, SCREEN_LIMITS, type ScreenMessage } from "@fdash-app/contracts";
import type { EntryNameDto } from "../workspace/workspace-state.ts";
import { folderView } from "./folder-view.ts";
import { leadsToFile, nameKey, type Row, rowOrder, type ViewOptions } from "./listing-view.ts";
import type { ListingNarrowing } from "./narrowing.ts";

export interface FileList {
  /** The whole listing of the folder. */
  readonly rows: readonly Row[];
  readonly options: ViewOptions;
  readonly narrowing: ListingNarrowing | null;
  /** Whether the viewer opens a file of this name; the same function while its answers are the same. */
  readonly opens: (name: string) => boolean;
}

interface Files {
  readonly from: FileList;
  readonly files: readonly Row[];
  readonly indexes: ReadonlyMap<string, number>;
}

/** Two viewers may pick from one view, by another narrowing or for another type; a third picks again. */
const KEPT_PICKS = 2;
/** The files of a view, picked once: a step through a large folder only looks them up. */
const picked = new WeakMap<readonly Row[], readonly Files[]>();

function filesOf(list: FileList): Files {
  const view = folderView(list.rows, list.options);
  const { narrowing, opens } = list;
  const known = picked.get(view) ?? [];
  const same = known.find(({ from }) => from.narrowing === narrowing && from.opens === opens);
  if (same !== undefined) return same;
  const files = view.filter(
    (row) => leadsToFile(row) && (narrowing === null || narrowing.keeps(row)) && opens(row.displayName),
  );
  const indexes = new Map(files.map((row, index) => [nameKey(row.name), index]));
  const found = { from: list, files, indexes };
  picked.set(view, [found, ...known].slice(0, KEPT_PICKS));
  return found;
}

/** A file in the list that a viewer steps through. */
interface Place {
  readonly shown: Row;
  readonly index: number;
  readonly count: number;
  readonly at: (index: number) => Row | undefined;
}

/**
 * A file the list does not show counts where it would stand, and so does one that is gone but was in `before`, an earlier
 * listing of the folder. `undefined` for a file in neither.
 */
function placeOf(list: FileList, name: EntryNameDto, before: readonly Row[]): Place | undefined {
  const { files, indexes } = filesOf(list);
  const listed = indexes.get(nameKey(name));
  if (listed !== undefined) {
    const shown = files[listed];
    return shown === undefined
      ? undefined
      : { shown, index: listed, count: files.length, at: (index) => files[index] };
  }
  const key = nameKey(name);
  const isAsked = (row: Row) => nameKey(row.name) === key;
  const shown = list.rows.find(isAsked) ?? before.find(isAsked);
  if (shown === undefined) return undefined;
  const index = placeFor(files, shown, list.options);
  const at = (each: number) => (each === index ? shown : files[each < index ? each : each - 1]);
  return { shown, index, count: files.length + 1, at };
}

/** How many of the sorted `files` come before `row`. */
function placeFor(files: readonly Row[], row: Row, options: ViewOptions): number {
  const compare = rowOrder(options, [row]);
  let from = 0;
  let to = files.length;
  while (from < to) {
    const middle = (from + to) >> 1;
    const file = files[middle];
    if (file !== undefined && compare(file, row) < 0) from = middle + 1;
    else to = middle;
  }
  return from;
}

/** The files next to one ({@link placeOf}), for a page. */
export function fileNeighbours(
  list: FileList,
  name: EntryNameDto,
  before: readonly Row[] = [],
): FrameNeighbours | undefined {
  const place = placeOf(list, name, before);
  if (place === undefined) return undefined;
  const { shown, index, count, at } = place;
  const previous = at(index - 1);
  const next = at(index + 1);
  return {
    index,
    count,
    first: fileOf(at(0) ?? shown),
    ...(previous === undefined ? {} : { previous: fileOf(previous) }),
    ...(next === undefined ? {} : { next: fileOf(next) }),
    last: fileOf(at(count - 1) ?? shown),
  };
}

export type FilesAround = Omit<Extract<ScreenMessage, { type: "around" }>, "type" | "n" | "path">;

/** Some files on both sides of one ({@link placeOf}), for a screen: it goes on without waiting for an answer at each step. */
export function filesAround(
  list: FileList,
  name: EntryNameDto,
  before: readonly Row[] = [],
): FilesAround | undefined {
  const place = placeOf(list, name, before);
  if (place === undefined) return undefined;
  const { shown, index, count, at } = place;
  const near = (step: 1 | -1) =>
    Array.from({ length: SCREEN_LIMITS.neighbours }, (_, by) => at(index + step * (by + 1))).flatMap((row) =>
      row === undefined ? [] : [namedFile(row)],
    );
  return {
    before: near(-1),
    after: near(1),
    first: namedFile(at(0) ?? shown),
    last: namedFile(at(count - 1) ?? shown),
    index,
    count,
  };
}

const namedFile = ({ path, displayName }: Row) => ({ path, displayName });

function fileOf({ path, displayName, size }: Row): FrameNeighbours["first"] {
  return { path, displayName, ...(size === undefined ? {} : { size }) };
}
