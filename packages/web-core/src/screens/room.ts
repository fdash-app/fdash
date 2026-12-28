import { clampSplit, splitBounds } from "../layout/split.ts";

/** From this width on, in rem, the details of a split stand beside what they belong to. */
const SPLIT_FROM = 64;
/** Below this width a table shows its `narrow` columns below the first one, or not at all, and a footer no quiet texts. */
const NARROW_BELOW = 34;

/** What stands left of the border to the details, in percent, by the share the details want. */
const BORDER = { less: 100 * (2 / 3), half: 50, more: 100 / 3 } as const;
/** The least width of each side, in rem. */
const LEAST_SIDE = 20;

/** Where the border to the details stands in a tab of this width; `moved` is where the user put it. */
export function detailsBorder(
  widthInRem: number,
  share: "less" | "more" | undefined,
  moved: number | undefined,
): { readonly ratio: number; readonly min: number; readonly max: number; readonly least: number } {
  const ratio = clampSplit(moved ?? BORDER[share ?? "half"], widthInRem, LEAST_SIDE);
  return { ratio, ...splitBounds(widthInRem, LEAST_SIDE), least: LEAST_SIDE };
}

/** What the width of the tab allows; only the functions here decide by it, never the author nor a drawn part. */
export const standBeside = (widthInRem: number): boolean => widthInRem >= SPLIT_FROM;
export const isNarrowTable = (widthInRem: number): boolean => widthInRem < NARROW_BELOW;
export const showsNotes = (widthInRem: number): boolean => widthInRem >= NARROW_BELOW;

/** A part of a bar: how wide it is, and when it goes into the menu; without `leaves` it never does. */
interface FittingPart {
  readonly width: number;
  readonly leaves: "first" | "later" | "last" | undefined;
}

/** Which parts of a bar stand in it, by their places. What goes, goes from the end, and the menu that takes it always has its room. */
export function fitting(
  parts: readonly FittingPart[],
  {
    room,
    gap,
    menu,
    hasMenu,
  }: {
    readonly room: number;
    readonly gap: number;
    readonly menu: number;
    /** The menu is there also when all of them fit. */
    readonly hasMenu: boolean;
  },
): ReadonlySet<number> {
  const shown = new Set(parts.keys());
  // Not laid out, as in a tab that does not show.
  if (room <= 0) return shown;
  const isFitting = () => {
    const widths = [...shown].map((at) => parts[at]?.width ?? 0);
    if (hasMenu || shown.size < parts.length) widths.push(menu);
    return widths.reduce((sum, width) => sum + width, 0) + Math.max(0, widths.length - 1) * gap <= room;
  };
  const fromTheEnd = [...parts.entries()].reverse();
  for (const turn of ["first", "later", "last"] as const)
    for (const [at, { leaves }] of fromTheEnd) {
      if (leaves !== turn) continue;
      if (isFitting()) return shown;
      shown.delete(at);
    }
  return shown;
}
