import type { ScreenElement } from "@fdash-app/contracts";

/** What a part gets of a width or a height, all in units. */
type PartSize =
  | { readonly units: number }
  /** So many shares of what the others leave, but not less than `least`. */
  | { readonly shares: number; readonly least: number };

/** One of the parts that divide a width or a height. */
export interface SizedPart {
  readonly id: string;
  readonly size: PartSize;
  /** How small the user can make it. */
  readonly least: number;
}

/** How the parts of a row stand in the room it has. */
export type RowRoom =
  | { readonly stands: "beside"; readonly parts: readonly SizedPart[] }
  /** They lack room even without those that may go: each has the whole width. */
  | { readonly stands: "below"; readonly ids: readonly string[] };

/** Less than this nobody can use, unless the author says so. */
const LEAST_UNITS = 12;

/**
 * Whether the parts of a row fit beside each other. Where they do not, first those go that may be left out, the last one first, then
 * the details, which then lie over the screen; and when that is not enough the others stand below each other.
 */
export function rowRoom(parts: readonly ScreenElement[], room: number): RowRoom {
  let left = parts.flatMap((part) =>
    // A dialog stands in front of the screen, wherever it is written.
    part.type === "splitter" || part.type === "dialog" ? [] : [{ part, ...sizeOf(part, LEAST_UNITS) }],
  );
  const lacksRoom = () => left.reduce((sum, { size }) => sum + leastOf(size), 0) > room;
  const mayGo = [
    ...left.filter(({ part }) => "littleRoom" in part && part.littleRoom === "hide").toReversed(),
    ...left.filter(({ part }) => part.type === "details"),
  ];
  for (const one of mayGo) if (lacksRoom()) left = left.filter((other) => other !== one);
  if (lacksRoom())
    return {
      stands: "below",
      ids: left.flatMap(({ part }) => (part.type === "spacer" ? [] : [part.id])),
    };
  return { stands: "beside", parts: left.map(({ part, size, least }) => ({ id: part.id, size, least })) };
}

/** How a part is sized in one direction; `usual`: its least where the author says nothing. */
export function sizeOf(part: ScreenElement, usual: number): Omit<SizedPart, "id"> {
  if (part.type === "spacer") return { size: { shares: 1, least: 0 }, least: 0 };
  if (part.type !== "row" && part.type !== "column" && part.type !== "details")
    return { size: { shares: 1, least: usual }, least: usual };
  const { units, shares = 1, atLeast = usual } = part;
  return units === undefined
    ? { size: { shares, least: atLeast }, least: atLeast }
    : { size: { units }, least: Math.min(units, atLeast) };
}

const leastOf = (size: PartSize) => ("units" in size ? size.units : size.least);

/** What each part gets of the room, in units. */
export function shared(parts: readonly SizedPart[], room: number): Map<string, number> {
  const widths = new Map<string, number>();
  let sharing: { readonly id: string; readonly shares: number; readonly least: number }[] = [];
  let left = room;
  for (const { id, size } of parts)
    if ("units" in size) {
      widths.set(id, size.units);
      left -= size.units;
    } else sharing.push({ id, ...size });
  // One that would get less than its least takes that, and the others share what is left then.
  for (;;) {
    const all = sharing.reduce((sum, { shares }) => sum + shares, 0);
    const each = (shares: number) => (left * shares) / all;
    const tooNarrow = sharing.filter(({ shares, least }) => each(shares) < least);
    if (tooNarrow.length === 0) {
      for (const { id, shares } of sharing) widths.set(id, each(shares));
      return widths;
    }
    for (const { id, least } of tooNarrow) {
      widths.set(id, least);
      left -= least;
    }
    sharing = sharing.filter((one) => !tooNarrow.includes(one));
  }
}
