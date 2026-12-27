import type { EntryNameDto } from "@fdash-app/web-core";
import { cursorAfterRowsChange, cursorIndex, nameKey, type Row } from "@fdash-app/web-core";
import { useLayoutEffect, useMemo, useRef } from "react";

/**
 * The index of the cursor's row, or of the row that takes its place when it went away: the same one that
 * `useCursorKeepsPlace` moves the cursor to afterwards, so no drawing between shows the cursor elsewhere.
 * `source`: what the rows are of; rows of something else are not compared.
 */
export function useCursorIndex(source: string, rows: readonly Row[], cursor: EntryNameDto | null): number {
  /** The last rows with the cursor's row among them. */
  const last = useRef<{ readonly source: string; readonly rows: readonly Row[] } | null>(null);
  const index = useMemo(() => {
    const found = cursorIndex(rows, cursor);
    if (last.current?.source !== source || isAt(rows, found, cursor)) return found;
    return cursorIndex(rows, cursorAfterRowsChange(last.current.rows, rows, cursor) ?? cursor);
  }, [source, rows, cursor]);
  useLayoutEffect(() => {
    if (isAt(rows, index, cursor)) last.current = { source, rows };
  }, [source, rows, cursor, index]);
  return index;
}

function isAt(rows: readonly Row[], index: number, name: EntryNameDto | null): boolean {
  const row = rows[index];
  return row !== undefined && name !== null && nameKey(row.name) === nameKey(name);
}
