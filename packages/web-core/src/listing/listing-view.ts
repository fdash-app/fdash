/**
 * What a panel shows of a listing (brief 11.6, G46): hidden entries filtered, folders first, then
 * sorted by the tab's sort key. Names are compared by `displayName` with an `Intl.Collator`, ties
 * by the exact name, so names that are not valid UTF-8 sort and filter like any other name and the
 * order is total. A folder's view starts with its parent row (`..`, owner decision 2026-12-20),
 * whatever the sort. Cursor moves, ranges and the type-to-filter narrowing work on this view.
 */
import type { EntryDto, LinkTargetKindDto, VfsPathDto } from "@fdash-app/contracts";
import { type AppLocation, isRootPath, offeredLocations } from "../roots/app-root.ts";
import type { SortSpec } from "../tab-kinds/folder/index.ts";
import { type EntryNameDto, sameName } from "../workspace/tab-location.ts";
import { PARENT_ROW_NAME } from "./parent-row-name.ts";

export interface LinkTo {
  readonly kind: LinkTargetKindDto;
  /** Where that is in the storage; absent for a target that is in no root. */
  readonly path?: VfsPathDto | undefined;
}

/**
 * One row of a panel: an entry of a folder, a root in the roots overview, or the parent row first
 * in a folder (`kind: "parent"`). `name` identifies the row for the cursor and the selection (a
 * root's id in the overview, `..` for the parent row, which is never selected).
 */
export interface Row {
  readonly name: EntryNameDto;
  readonly displayName: string;
  /**
   * Describes the row beside its name (the volume name of a drive): drawn after the name as secondary text and
   * found by the filter, but never part of the name, so tabs, paths and sorting do not know it.
   */
  readonly secondary?: string | undefined;
  readonly kind: "root" | "parent" | EntryDto["kind"];
  /**
   * What a link leads to, and where: absent for other rows, and for a link that leads nowhere. Shown and
   * opened, a row behaves as this (`actsAs`); what changes or removes files takes it for its `kind`, the link.
   */
  readonly link?: LinkTo | undefined;
  /**
   * Of a file that is a shortcut to a folder of the storage (`.lnk`): that folder. Opening the row goes there and it
   * has the folder icon; for all else it is the file it is.
   */
  readonly shortcut?: VfsPathDto | undefined;
  readonly size?: number | undefined;
  readonly mtimeMs: number;
  readonly isHidden: boolean;
  /**
   * Where the row leads: the entry's or the root's path. The parent row holds the folder shown;
   * opening it goes to that folder's parent (`navigate.parent`).
   */
  readonly path: VfsPathDto;
  /** A root, or a link to a folder, on a disk that is taken out. */
  readonly removable?: boolean | undefined;
  /** A root that cannot be written (entries: always false; their root decides). */
  readonly readOnly: boolean;
  /** Direct children of a folder, when the listing counted them (absent: unknown). */
  readonly childCount?: number | undefined;
}

export function entryRows(entries: readonly EntryDto[]): readonly Row[] {
  return entries.map((entry) => ({
    name: lastSegment(entry.path),
    displayName: entry.displayName,
    kind: entry.kind,
    size: entry.size,
    mtimeMs: entry.mtimeMs,
    isHidden: entry.isHidden,
    path: entry.path,
    readOnly: false,
    ...(entry.shortcut === undefined ? {} : { shortcut: entry.shortcut }),
    ...(entry.childCount === undefined ? {} : { childCount: entry.childCount }),
    ...linkOf(entry.symlink?.target, entry.symlink?.targetKind),
  }));
}

function linkOf(path: VfsPathDto | undefined, kind: LinkTargetKindDto | undefined): Pick<Row, "link"> {
  if (kind === undefined) return {};
  return { link: path === undefined ? { kind } : { kind, path } };
}

/** The rows of the roots overview: links to the offered locations, never the folders themselves. */
export function rootRows(locations: readonly AppLocation[]): readonly Row[] {
  return offeredLocations(locations).map((location) => ({
    // What the cursor is kept by: the id for a root, so that going up from it finds its row.
    name: isRootPath(location.path) ? location.path.rootId : JSON.stringify(location.path),
    displayName: location.label,
    secondary: location.volumeName,
    kind: "root",
    mtimeMs: 0,
    isHidden: false,
    path: location.path,
    readOnly: location.readOnly,
    ...(location.removable === true ? { removable: true } : {}),
  }));
}

/**
 * The parent row of a folder's view: shown as `..`, it opens the parent folder (the roots overview
 * from a root, the folder holding the archive from a mount's root).
 */
function parentRow(location: VfsPathDto): Row {
  return {
    name: PARENT_ROW_NAME,
    displayName: "..",
    kind: "parent",
    mtimeMs: 0,
    isHidden: false,
    path: location,
    readOnly: false,
  };
}

/** A view with the parent row first when it shows a folder (`null`: the roots overview has none). */
export function withParentRow(view: readonly Row[], location: VfsPathDto | null): readonly Row[] {
  return location === null ? view : [parentRow(location), ...view];
}

export function isParentRow(row: Row): boolean {
  return row.kind === "parent";
}

/** The row of an entry of the folder. */
export interface EntryRow extends Row {
  readonly kind: EntryDto["kind"];
}

/** Rows an action can apply to and a selection can hold: entries, never roots or the parent row. */
export function isEntryRow(row: Row): row is EntryRow {
  return row.kind !== "root" && row.kind !== "parent";
}

/** The rows a view counts (the status line's items): all but the parent row. */
export function itemCount(view: readonly Row[]): number {
  return view.filter((row) => !isParentRow(row)).length;
}

/** The text a filter looks in: the name and what describes it, as the row shows them. */
export function rowText(row: Row): string {
  return row.secondary === undefined ? row.displayName : `${row.displayName} ${row.secondary}`;
}

/** What a row is when it is shown or opened: a link is what it leads to, where that is known. */
export function actsAs(row: Row): Row["kind"] {
  return row.link?.kind ?? row.kind;
}

/** Rows that open as folders: roots, directories and links to them. */
export function leadsToFolder(row: Row): boolean {
  const kind = actsAs(row);
  return kind === "root" || kind === "directory";
}

/** Rows that open as files: files and links to them. */
export function leadsToFile(row: Row): boolean {
  return actsAs(row) === "file";
}

export interface ViewOptions {
  readonly sort: SortSpec;
  readonly showHidden: boolean;
  readonly collator: Intl.Collator;
}

function lastSegment(path: VfsPathDto): EntryNameDto {
  const name = path.segments.at(-1);
  if (name === undefined) throw new Error("An entry path has at least one segment");
  return name;
}

/** The extension shown and sorted on: after the last dot, not for folders or names like `.bashrc`. */
export function extensionOf(entry: Row): string {
  if (leadsToFolder(entry)) return "";
  const dot = entry.displayName.lastIndexOf(".");
  return dot <= 0 ? "" : entry.displayName.slice(dot + 1);
}

/** The name without its extension, shown where a column of its own shows the extension. */
export function nameBeforeExtension(entry: Row): string {
  const extension = extensionOf(entry);
  return extension === "" ? entry.displayName : entry.displayName.slice(0, -extension.length - 1);
}

/** A collator for names: numeric (`file2` before `file10`), case and accents as minor differences. */
export function nameCollator(locale: string): Intl.Collator {
  return new Intl.Collator(locale, { numeric: true, sensitivity: "variant" });
}

/** Entries in view order (hidden ones filtered); {@link withParentRow} adds the parent row. */
export function viewEntries(entries: readonly Row[], options: ViewOptions): readonly Row[] {
  const visible = options.showHidden ? [...entries] : entries.filter((entry) => !entry.isHidden);
  return visible.sort(rowOrder(options, visible));
}

/** The order of a view, as a comparison of the `rows` it is asked for. */
export function rowOrder(
  { sort, collator }: Pick<ViewOptions, "sort" | "collator">,
  rows: readonly Row[],
): (a: Row, b: Row) => number {
  const byName = (a: Row, b: Row) =>
    collator.compare(a.displayName, b.displayName) || exactOrder(a.name, b.name);
  const byKey = keyComparator(sort.key, collator, rows);
  const direction = sort.dir === "asc" ? 1 : -1;
  return (a, b) => {
    const folders = Number(leadsToFolder(b)) - Number(leadsToFolder(a));
    if (folders !== 0) return folders;
    return direction * (byKey(a, b) || byName(a, b));
  };
}

function keyComparator(
  key: SortSpec["key"],
  collator: Intl.Collator,
  rows: readonly Row[],
): (a: Row, b: Row) => number {
  switch (key) {
    case "name":
      return () => 0;
    case "ext": {
      // Each extension once, not twice per comparison (a sort compares n log n times).
      const extensions = new Map(rows.map((row) => [row, extensionOf(row)]));
      return (a, b) => {
        const extA = extensions.get(a) ?? extensionOf(a);
        const extB = extensions.get(b) ?? extensionOf(b);
        return extA === extB ? 0 : collator.compare(extA, extB);
      };
    }
    case "size":
      return (a, b) => (a.size ?? -1) - (b.size ?? -1);
    case "mtime":
      return (a, b) => a.mtimeMs - b.mtimeMs;
  }
}

/** A string equal for equal names only (text and bytes never collide): for sets and maps. */
export function nameKey(name: EntryNameDto): string {
  return typeof name === "string" ? `t${name}` : `b${name.bytes}`;
}

/** A total order on names: text before bytes, then code units or base64 text. */
function exactOrder(a: EntryNameDto, b: EntryNameDto): number {
  const keyA = nameKey(a);
  const keyB = nameKey(b);
  return keyA < keyB ? -1 : keyA > keyB ? 1 : 0;
}

/** Index of the entry named `name`, or -1. */
export function indexOfName(view: readonly Row[], name: EntryNameDto | null): number {
  return name === null ? -1 : view.findIndex((entry) => sameName(entry.name, name));
}

export type CursorMove = { readonly by: number } | { readonly to: "first" | "last" };

/**
 * The index of the cursor row: the named row, else (not set yet, or the entry vanished) the first row, which in a
 * folder is the parent row (owner decision 2027-01-01). -1 for an empty view.
 */
export function cursorIndex(view: readonly Row[], cursor: EntryNameDto | null): number {
  const index = indexOfName(view, cursor);
  if (index !== -1 || view.length === 0) return index;
  return 0;
}

/** The first row that is not the parent row: where a filter puts the cursor. The parent row when there is no other. */
export function firstEntryRow(view: readonly Row[]): Row | undefined {
  return view.find((row) => !isParentRow(row)) ?? view[0];
}

/**
 * Where the cursor goes. A cursor not in the view counts as being where {@link cursorIndex} puts
 * it, which is where the panel shows it. Moves stop at the ends: Home goes to the parent row.
 * `null` for an empty view.
 */
export function moveCursor(
  view: readonly Row[],
  cursor: EntryNameDto | null,
  move: CursorMove,
): EntryNameDto | null {
  if (view.length === 0) return null;
  const current = cursorIndex(view, cursor);
  const target =
    "to" in move
      ? move.to === "first"
        ? 0
        : view.length - 1
      : Math.min(view.length - 1, Math.max(0, current + move.by));
  return view[target]?.name ?? null;
}

/** The row the cursor is on ({@link cursorIndex}). */
export function cursorRow(view: readonly Row[], cursor: EntryNameDto | null): Row | undefined {
  return view[cursorIndex(view, cursor)];
}

/** Names from `from` to `to` inclusive, in view order, without the parent row (Shift selections). */
export function rangeNames(
  view: readonly Row[],
  from: EntryNameDto | null,
  to: EntryNameDto,
): EntryNameDto[] {
  const end = indexOfName(view, to);
  if (end === -1) return [];
  const startIndex = indexOfName(view, from);
  const start = startIndex === -1 ? end : startIndex;
  return view
    .slice(Math.min(start, end), Math.max(start, end) + 1)
    .filter((row) => !isParentRow(row))
    .map((row) => row.name);
}

/** Selected entries in view order with their total size (folders count as 0). */
export function selectionSummary(
  view: readonly Row[],
  selection: readonly EntryNameDto[],
): { readonly count: number; readonly bytes: number } {
  const selected = new Set(selection.map(nameKey));
  let count = 0;
  let bytes = 0;
  for (const entry of view) {
    if (isParentRow(entry) || !selected.has(nameKey(entry.name))) continue;
    count += 1;
    bytes += entry.kind === "file" ? (entry.size ?? 0) : 0;
  }
  return { count, bytes };
}
