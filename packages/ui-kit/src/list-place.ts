import { useLayoutEffect, useRef } from "react";
import type { RowScroll } from "./row-scroll.ts";

/** Where a list was scrolled to. */
export interface ListPlace {
  /** What it showed ({@link ListPlaceOptions.content}). */
  readonly content: string;
  /** The row at its top, with the hidden part of it as a fraction: row heights differ between layouts. */
  readonly row: number;
  /** That row and the next ones, as far as they are known: by them it is found again when rows came or went above it. */
  readonly topIds?: string[] | undefined;
  readonly cursorIndex: number;
  /** The row under the cursor. */
  readonly cursorId?: string | undefined;
}

/**
 * So many rows are remembered from the top. Two of them have to agree on where they are now: one alone may have moved itself.
 * Two that move together, such as files written at once in a list by date, carry the list along; that is accepted.
 */
const TOP_ROWS = 3;

/** How far from its old place the row at the top is looked for: a reload brings a few new files, and each look costs. */
const FAR = 200;

/** Keeps the places of lists that are not shown now; the app holds it. */
export interface ListPlaces {
  get(id: string): ListPlace | undefined;
  set(id: string, place: ListPlace): void;
}

export interface ListPlaceOptions {
  /** Which list is shown (a tab); one component may show several in turn. */
  readonly id: string;
  /** What it shows (its folder): a place counts only for the same. */
  readonly content: string;
  readonly places: ListPlaces;
}

/** What the list was when its place was last looked after. */
interface Drawn {
  readonly id: string | undefined;
  readonly content: string;
  readonly loaded: boolean;
  readonly cursorIndex: number;
  readonly cursorId: string | undefined;
  readonly cursorFor: string | undefined;
  readonly cursorAsked: number;
  readonly height: number;
  readonly rowHeight: number;
}

/**
 * Keeps the cursor row in view, and with `place` brings a list that is shown again back to where it
 * was, also when it was drawn by another component meanwhile. A cursor that has not moved since stays
 * where it is, even out of view; one that has, or that a key asked for (`cursorAsked` is another number), comes into view. So a list that only gets another height (a
 * bar appears, the window or the rows change their size) follows its cursor only when that was in view. Rows that come or
 * go above the view move neither it nor a cursor out of it: the same row stays at the top, unless the list is at its start.
 */
export function useListPlace(options: {
  readonly scroll: RowScroll;
  readonly place: ListPlaceOptions | undefined;
  readonly loaded: boolean;
  /** Which row stands at an index; `undefined` where none is known. */
  readonly rowIdAt: (index: number) => string | undefined;
  readonly cursorIndex: number;
  /** The row that the cursor is meant for, also when it is gone and another one stands in for it, or when it is not known yet. */
  readonly cursorFor: string | undefined;
  readonly cursorAsked: number;
  readonly height: number;
  readonly rowHeight: number;
}): void {
  const { scroll, place, loaded, rowIdAt, cursorIndex, cursorFor, cursorAsked, height, rowHeight } = options;
  const cursorId = rowIdAt(cursorIndex);
  const latestIdAt = useRef(rowIdAt);
  latestIdAt.current = rowIdAt;
  const id = place?.id;
  const places = place?.places;
  const content = place?.content ?? "";
  /** The place to return to once the rows are there. */
  const awaited = useRef<ListPlace | undefined>(undefined);
  const drawn = useRef<Drawn | undefined>(undefined);
  /** The place at the last drawing, and of which list. */
  const last = useRef<{ readonly id: string | undefined; readonly place: ListPlace } | undefined>(undefined);

  useLayoutEffect(() => {
    if (id === undefined || places === undefined) return;
    awaited.current = places.get(id);
    if (awaited.current === undefined) scroll.moveTo(0);
  }, [id, places, scroll]);

  // Every time it is drawn, before the cursor is looked after: the rows may be others.
  useLayoutEffect(() => {
    const before = last.current;
    if (awaited.current !== undefined || before?.id !== id || before?.place.content !== content) return;
    const row = rowNow(before.place, rowIdAt);
    if (row !== before.place.row) scroll.moveTo(row * rowHeight);
  });

  useLayoutEffect(() => {
    if (height === 0) return;
    const saved = awaited.current?.content === content ? awaited.current : undefined;
    if (saved !== undefined && !loaded) return;
    awaited.current = undefined;
    const before = drawn.current;
    const now = { id, content, loaded, cursorIndex, cursorId, cursorFor, cursorAsked, height, rowHeight };
    drawn.current = now;
    let offset = saved === undefined ? scroll.offset() : rowNow(saved, latestIdAt.current) * rowHeight;
    const isLeft =
      saved === undefined
        ? before !== undefined &&
          isSame(before, now, latestIdAt.current) &&
          !wasInView(before, last.current?.place.row ?? 0)
        : isSameCursor(
            { ...saved, cursorId: saved.cursorId, cursorFor: saved.cursorId },
            now,
            latestIdAt.current,
          );
    if (cursorIndex >= 0 && !isLeft) {
      const top = cursorIndex * rowHeight;
      offset = Math.min(offset, top);
      offset = Math.max(offset, top + rowHeight - height);
    }
    scroll.moveTo(offset);
  }, [id, content, loaded, cursorIndex, cursorId, cursorFor, cursorAsked, height, rowHeight, scroll]);

  // Every time it is drawn: when the list goes away, its element may have changed already.
  useLayoutEffect(() => {
    const row = scroll.offset() / rowHeight;
    const topIds = idsFrom(Math.floor(row), rowIdAt);
    const now = { content, row, topIds, cursorIndex, cursorId: cursorFor ?? cursorId };
    last.current = { id, place: now };
    if (id !== undefined) places?.set(id, awaited.current ?? now);
  });
}

type IdAt = (index: number) => string | undefined;

function idsFrom(top: number, rowIdAt: IdAt): string[] {
  const ids: string[] = [];
  for (let id = rowIdAt(top); id !== undefined && ids.length < TOP_ROWS; id = rowIdAt(top + ids.length))
    ids.push(id);
  return ids;
}

/**
 * Where the rows that were at the top are now, with the hidden part of the first. A list at its start stays there and shows
 * what is new; so does one whose rows went different ways.
 */
function rowNow({ row, topIds = [] }: ListPlace, rowIdAt: IdAt): number {
  const top = Math.floor(row);
  if (topIds.length < 2 || row === 0) return row;
  const areAt = (first: number) => topIds.filter((id, at) => rowIdAt(first + at) === id).length >= 2;
  for (let far = 0; far <= FAR; far += 1) {
    if (areAt(top + far)) return row + far;
    if (areAt(top - far)) return Math.max(0, row - far);
  }
  return row;
}

type Cursor = Pick<Drawn, "cursorIndex" | "cursorId" | "cursorFor">;

/** The cursor did not move: it is meant for the same row, stands on it, or stands in the place of one that is gone. */
function isSameCursor(before: Cursor, now: Cursor, rowIdAt: IdAt): boolean {
  if (before.cursorFor !== undefined && before.cursorFor === now.cursorFor) return true;
  if (before.cursorId !== undefined && before.cursorId === now.cursorId) return true;
  return before.cursorIndex === now.cursorIndex && !isNear(before.cursorId, now.cursorIndex, rowIdAt);
}

function isNear(id: string | undefined, index: number, rowIdAt: IdAt): boolean {
  if (id === undefined) return false;
  for (let far = 0; far <= FAR; far += 1)
    if (rowIdAt(index + far) === id || rowIdAt(index - far) === id) return true;
  return false;
}

/** The same list with the same cursor: only sizes changed, or rows around it. */
function isSame(before: Drawn, now: Drawn, rowIdAt: IdAt): boolean {
  return (
    before.id === now.id &&
    before.content === now.content &&
    before.loaded === now.loaded &&
    before.cursorAsked === now.cursorAsked &&
    isSameCursor(before, now, rowIdAt)
  );
}

/** Whether the cursor's row, or a part of it, was in view with `row` at the top. */
function wasInView({ cursorIndex, height, rowHeight }: Drawn, row: number): boolean {
  return cursorIndex >= Math.floor(row) && cursorIndex < row + height / rowHeight;
}
