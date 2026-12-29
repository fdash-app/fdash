import { useLayoutEffect, useRef } from "react";
import { indentOf, PICTURE_ASPECT } from "./record-lead.ts";
import type { RecordColumn, RecordParts, RecordRow } from "./record-types.ts";
import { hasSign } from "./tone-icon.tsx";

/** Letters a `fit` column may take before its texts are cut. */
const MOST_LETTERS = 28;

/** What the columns had to show so far: one never gets narrower while one scrolls. */
export interface ColumnNeeds {
  /** The most letters of each column, by its id. */
  readonly letters: ReadonlyMap<string, number>;
  /** The most icons before the first column: the indent of a tree and the arrow that folds. */
  readonly icons: number;
}

export function useColumnNeeds(
  shown: readonly RecordColumn[],
  columns: readonly RecordColumn[],
  rows: readonly (readonly [number, RecordRow | undefined])[],
): ColumnNeeds {
  const known = useRef<ColumnNeeds>({ letters: new Map(), icons: 0 });
  const seen = rows.flatMap(([, row]) => (row === undefined || row.heading ? [] : [row]));
  const letters = new Map<string, number>();
  for (const column of shown) {
    const at = columns.indexOf(column);
    const least = Math.max(known.current.letters.get(column.id) ?? 0, column.title.length + 2);
    const most = Math.max(least, ...seen.map((row) => lettersOf(row, at)));
    letters.set(column.id, column.width === "fit" ? Math.min(MOST_LETTERS, most) : most);
  }
  const icons = seen.map((row) => indentOf(row) + (row.collapsed === undefined ? 0 : 1));
  const next = { letters, icons: Math.max(known.current.icons, ...icons) };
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

/**
 * The columns of the grid. As long as there is room for all that they show, none is cut, and what is left over is shared: a `wide` column
 * takes three times as much. When some is missing, each that shares may lose that much, down to its least width, and the `fit` columns
 * get narrower only after that; then the app takes columns away.
 */
export function recordTemplate(
  columns: readonly RecordColumn[],
  { ticks, actions, pictures }: RecordParts,
  { letters, icons }: ColumnNeeds,
): string {
  const before = [
    ...(icons > 0 ? [`${icons} * (var(--fd-row-icon-size) + var(--fd-space) * 1.5)`] : []),
    ...(pictures === undefined
      ? []
      : [`${PICTURE_ASPECT[pictures]} * var(--fd-picture-row) + var(--fd-space) * 1.5`]),
  ];
  const needs = columns.map(({ id }, at) =>
    [`${letters.get(id) ?? 0}ch`, "var(--fd-space) * 3", ...(at === 0 ? before : [])].join(" + "),
  );
  const tick = ticks ? ["var(--fd-row-height)"] : [];
  const menu = actions ? ["var(--fd-row-icon-hit)"] : [];
  const missing = `max(0px, ${[...tick, ...needs, ...menu].join(" + ")} - 100%)`;
  // One that takes what is left, or a table of short columns would leave the end empty.
  const isAllFit = columns.every(({ width }) => width === "fit");
  const own = columns.map(({ width, least }, at) => {
    // Alone it takes whatever there is.
    if (columns.length === 1) return "minmax(0, 1fr)";
    if (width === "fit" && !(isAllFit && at === 0)) return `minmax(${least}rem, calc(${needs[at]}))`;
    return `minmax(max(${least}rem, ${needs[at]} - ${missing}), ${width === "wide" ? 3 : 1}fr)`;
  });
  return [...tick, ...own, ...menu].join(" ");
}
