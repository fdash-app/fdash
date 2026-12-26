/**
 * The files before and after one in the list the user sees, for a viewer that steps through them (frame call
 * `viewer.neighbours`): the order, the hidden files and the narrowing are the list's own, never a second rule.
 */
import type { FrameNeighbours } from "@fdash-app/contracts";
import type { EntryNameDto } from "../workspace/workspace-state.ts";
import { folderView } from "./folder-view.ts";
import { nameKey, type Row, rowOrder, type ViewOptions } from "./listing-view.ts";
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

/** The files of a view, picked once: a step through a large folder only looks them up. */
const picked = new WeakMap<readonly Row[], Files>();

function filesOf(list: FileList): Files {
  const view = folderView(list.rows, list.options);
  const known = picked.get(view);
  if (known?.from.narrowing === list.narrowing && known.from.opens === list.opens) return known;
  const { narrowing, opens } = list;
  const files = view.filter(
    (row) => row.kind === "file" && (narrowing === null || narrowing.keeps(row)) && opens(row.displayName),
  );
  const indexes = new Map(files.map((row, index) => [nameKey(row.name), index]));
  const found = { from: list, files, indexes };
  picked.set(view, found);
  return found;
}

/** `undefined` when the folder has no entry `name`. A file the list does not show counts where it would stand. */
export function fileNeighbours(list: FileList, name: EntryNameDto): FrameNeighbours | undefined {
  const { files, indexes } = filesOf(list);
  const listed = indexes.get(nameKey(name));
  if (listed !== undefined) {
    const shown = files[listed];
    return shown === undefined
      ? undefined
      : around(shown, { index: listed, count: files.length }, (index) => files[index]);
  }
  const key = nameKey(name);
  const shown = list.rows.find((row) => nameKey(row.name) === key);
  if (shown === undefined) return undefined;
  const index = placeFor(files, shown, list.options);
  return around(shown, { index, count: files.length + 1 }, (at) =>
    at === index ? shown : files[at < index ? at : at - 1],
  );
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

function around(
  shown: Row,
  { index, count }: { readonly index: number; readonly count: number },
  at: (index: number) => Row | undefined,
): FrameNeighbours {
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

function fileOf({ path, displayName, size }: Row): FrameNeighbours["first"] {
  return { path, displayName, ...(size === undefined ? {} : { size }) };
}
