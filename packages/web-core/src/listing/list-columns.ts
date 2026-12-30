/** Which columns stand beside the Name in the details list, by its width (every user interface draws it by this). */

/** A column after the Name; `extra` is one of the plugins' columns, which leave from the last one. */
export type ListColumnId = "ext" | "size" | "mtime" | "extra";

export interface ShownColumn {
  readonly id: ListColumnId;
  readonly widthInRem: number;
}

/** The widths in rem. The Name takes what the others leave, never less than `name` while any of them stands. */
export const LIST_COLUMN_REM = {
  /** An icon and some 20 letters. */
  name: 12,
  ext: 4,
  size: 6,
  /** The date with its time, in full, in the locale's form and the ISO-like one. */
  mtime: 10.5,
  extra: 7,
  /** The padding of a row, both sides together. */
  around: 1,
} as const;

/**
 * The columns after the Name, in the order they are drawn. A column has its whole width or is not there: they leave as the
 * list gets narrower, Ext first, then the plugins' from the last one, then Modified, then Size, and the one the list is
 * sorted by only after all others. Before the list was measured all of them stand.
 */
export function listColumns(
  widthInRem: number | undefined,
  sortedBy: "name" | ListColumnId,
  extraCount: number,
): readonly ShownColumn[] {
  const column = (id: ListColumnId): ShownColumn => ({ id, widthInRem: LIST_COLUMN_REM[id] });
  const [ext, size, mtime] = [column("ext"), column("size"), column("mtime")];
  const extra = Array.from({ length: extraCount }, () => column("extra"));
  const drawn = [ext, size, mtime, ...extra];
  if (widthInRem === undefined) return drawn;
  // First the one that stays longest.
  const byDefault = [size, mtime, ...extra, ext];
  const staying = byDefault.toSorted((a, b) => Number(b.id === sortedBy) - Number(a.id === sortedBy));
  let room = widthInRem - LIST_COLUMN_REM.around - LIST_COLUMN_REM.name;
  const shown = new Set<ShownColumn>();
  for (const one of staying) {
    room -= one.widthInRem;
    if (room < 0) break;
    shown.add(one);
  }
  return drawn.filter((one) => shown.has(one));
}
