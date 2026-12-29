import { useLayoutEffect, useRef } from "react";
import type { RecordColumn, RecordParts, RecordRow } from "./record-types.ts";
import { hasSign } from "./tone-icon.tsx";

/** Letters a `fit` column may take before its texts are cut. */
const MOST_LETTERS = 28;

/** The most letters each `fit` column had to show so far: a column never gets narrower while one scrolls. */
export function useFitWidths(
  shown: readonly RecordColumn[],
  columns: readonly RecordColumn[],
  rows: readonly (readonly [number, RecordRow | undefined])[],
): ReadonlyMap<string, number> {
  const known = useRef<ReadonlyMap<string, number>>(new Map());
  const next = new Map<string, number>();
  for (const column of shown) {
    if (column.width !== "fit") continue;
    const at = columns.indexOf(column);
    const texts = rows.map(([, row]) => (row === undefined || row.heading ? 0 : lettersOf(row, at)));
    const least = Math.max(known.current.get(column.id) ?? 0, column.title.length + 2);
    next.set(column.id, Math.min(MOST_LETTERS, Math.max(least, ...texts)));
  }
  useLayoutEffect(() => {
    known.current = next;
  });
  return next;
}

function lettersOf(row: RecordRow, at: number): number {
  const cell = row.cells[at];
  if (cell === undefined) return 0;
  const isSigned = cell.error !== undefined || hasSign(cell.tone);
  // Heavy letters are wider.
  const letters = cell.text.length * (cell.strong === true ? 1.1 : 1);
  const before = cell.was === undefined ? 0 : cell.was.length + 1;
  return Math.max(letters + before + (isSigned ? 3 : 0), cell.info?.length ?? 0);
}

/** What does not fit is taken from the `fit` columns first, down to their least width; then the app takes columns away. */
export function recordTemplate(
  columns: readonly RecordColumn[],
  { ticks, actions }: RecordParts,
  widths: ReadonlyMap<string, number>,
): string {
  const own = columns.map((column) => {
    const letters = widths.get(column.id);
    // Alone it takes whatever there is.
    const least = columns.length === 1 ? "0" : `${column.least}rem`;
    if (letters !== undefined) return `minmax(${least}, calc(${letters}ch + var(--fd-space) * 3))`;
    return `minmax(${least}, ${column.width === "wide" ? 3 : 1}fr)`;
  });
  // One that takes what is left, or a table of short columns would leave the end empty.
  const [first] = columns;
  const all =
    widths.size === columns.length
      ? [`minmax(${columns.length === 1 ? 0 : (first?.least ?? 0)}rem, 1fr)`, ...own.slice(1)]
      : own;
  return [ticks ? "var(--fd-row-height)" : "", ...all, actions ? "var(--fd-row-icon-hit)" : ""]
    .join(" ")
    .trim();
}
