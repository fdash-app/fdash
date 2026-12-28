/** From this width on, in rem, there is room for a section that is folded only where there is little (`collapsed: "auto"`). */
const OPEN_FROM = 64;
/** Below this width a table shows its `narrow` columns below the first one, or not at all. */
const NARROW_BELOW = 34;

/** What the width of the tab allows; only the functions here decide by it, never the author nor a drawn part. */
export const opensSections = (widthInRem: number): boolean => widthInRem >= OPEN_FROM;
export const isNarrowTable = (widthInRem: number): boolean => widthInRem < NARROW_BELOW;

/** An action of a menu: how wide it is, and whether it is always seen. */
interface FittingPart {
  readonly width: number;
  readonly stays: boolean;
}

/** Which actions of a menu are seen, by their places. The others go behind its dots, from the end, and the dots always have their room. */
export function fitting(
  parts: readonly FittingPart[],
  {
    room,
    gap,
    more,
    hasMore,
  }: {
    readonly room: number;
    readonly gap: number;
    /** The width of the dots. */
    readonly more: number;
    /** They are there also when all of them fit. */
    readonly hasMore: boolean;
  },
): ReadonlySet<number> {
  const shown = new Set(parts.keys());
  // Not laid out, as in a tab that does not show.
  if (room <= 0) return shown;
  const isFitting = () => {
    const widths = [...shown].map((at) => parts[at]?.width ?? 0);
    if (hasMore || shown.size < parts.length) widths.push(more);
    return widths.reduce((sum, width) => sum + width, 0) + Math.max(0, widths.length - 1) * gap <= room;
  };
  for (const [at, { stays }] of [...parts.entries()].reverse()) {
    if (isFitting()) return shown;
    if (!stays) shown.delete(at);
  }
  return shown;
}
