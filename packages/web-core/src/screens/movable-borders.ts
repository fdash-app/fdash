import type { ScreenElement } from "@fdash-app/contracts";
import { type SizedPart, shared } from "./row-room.ts";

/** Where the user put borders: what the part before each has of the two parts beside it, in percent. */
export type MovedBorders = Readonly<Record<string, number>>;

/** A border that the user may move. */
export interface BorderPlace {
  readonly id: string;
  /** Which part is after it. */
  readonly at: number;
  /** Where the plugin wants it, which then keeps its place. */
  readonly value?: number | undefined;
  /** Where the plugin wants it back when the user resets it. */
  readonly beginning?: number | undefined;
}

/** Where a movable border stands, in percent of the two parts beside it. */
export interface MovableBorder extends BorderPlace {
  readonly ratio: number;
  readonly min: number;
  readonly max: number;
}

export interface Sizes {
  readonly parts: readonly SizedPart[];
  /** Of each part, in units. */
  readonly sizes: ReadonlyMap<string, number>;
  readonly borders: readonly MovableBorder[];
}

/**
 * How large the parts beside or below each other are. A border the user moved divides the room of the parts beside it anew. Only parts
 * joined by movable borders give and take, and none gets smaller than its least.
 */
export function sizesWith(
  parts: readonly SizedPart[],
  places: readonly BorderPlace[],
  room: number,
  moved: MovedBorders,
): Sizes {
  const sizes = shared(parts, room);
  const sizeAt = (at: number) => sizes.get(parts[at]?.id ?? "") ?? 0;
  for (const run of runsOf(places)) {
    if (run.every(({ id, value }) => (moved[id] ?? value) === undefined)) continue;
    const from = (run[0]?.at ?? 1) - 1;
    const joined = parts.slice(from, from + run.length + 1);
    const all = joined.reduce((sum, _, index) => sum + sizeAt(from + index), 0);
    const weights = [1];
    for (const { id, at, value } of run) {
      const ratio = within(moved[id] ?? value ?? percent(sizeAt(at - 1), sizeAt(at)), 1, 99);
      weights.push(((weights.at(-1) ?? 1) * (100 - ratio)) / ratio);
    }
    const anew = joined.map((part, index) => ({
      ...part,
      size: { shares: weights[index] ?? 1, least: part.least },
    }));
    for (const [id, size] of shared(anew, all)) sizes.set(id, size);
  }
  return withBorders(parts, places, sizes);
}

function withBorders(
  parts: readonly SizedPart[],
  places: readonly BorderPlace[],
  sizes: ReadonlyMap<string, number>,
): Sizes {
  const sizeAt = (at: number) => sizes.get(parts[at]?.id ?? "") ?? 0;
  const leastAt = (at: number) => Math.min(parts[at]?.least ?? 0, sizeAt(at));
  const borders = places.map((place): MovableBorder => {
    const { at } = place;
    const both = sizeAt(at - 1) + sizeAt(at);
    return {
      ...place,
      ratio: percent(sizeAt(at - 1), sizeAt(at)),
      min: percent(leastAt(at - 1), both - leastAt(at - 1)),
      max: percent(both - leastAt(at), leastAt(at)),
    };
  });
  return { parts, sizes, borders };
}

/** The sizes after one border was moved: the two parts beside it share anew what they had, and all others stay as they are. */
export function afterMove(before: Sizes, { at, min, max }: MovableBorder, ratio: number): Sizes {
  const [first, second] = [before.parts[at - 1], before.parts[at]];
  if (first === undefined || second === undefined) return before;
  const sizes = new Map(before.sizes);
  const both = (sizes.get(first.id) ?? 0) + (sizes.get(second.id) ?? 0);
  sizes.set(first.id, (both * within(ratio, min, max)) / 100);
  sizes.set(second.id, both - (sizes.get(first.id) ?? 0));
  return withBorders(before.parts, before.borders, sizes);
}

/** The borders whose place another one has when that at `at` was moved: itself, and those next to it. */
export const movedWith = ({ borders }: Sizes, { at }: BorderPlace): readonly MovableBorder[] =>
  borders.filter((one) => Math.abs(one.at - at) <= 1);

/**
 * Which borders among parts can be moved: those with a splitter whose two neighbours both stand. Without one of them the splitter is
 * not there, so what is kept for it is never used for two other parts.
 */
export function bordersAmong(
  elements: readonly ScreenElement[],
  parts: readonly { readonly id: string }[],
): readonly BorderPlace[] {
  const placeOf = (element: ScreenElement | undefined) =>
    element === undefined || element.type === "spacer" ? -1 : parts.findIndex(({ id }) => id === element.id);
  return elements.flatMap((element, index) => {
    if (element.type !== "splitter") return [];
    const at = placeOf(elements[index + 1]);
    const stands = at > 0 && placeOf(elements[index - 1]) === at - 1;
    return stands ? [{ id: element.id, at, value: element.value, beginning: element.beginning }] : [];
  });
}

/** Borders with one part between them, which gives and takes on both sides. */
function runsOf(places: readonly BorderPlace[]): readonly (readonly BorderPlace[])[] {
  const runs: BorderPlace[][] = [];
  for (const place of places) {
    const run = runs.at(-1);
    if (run?.at(-1)?.at === place.at - 1) run.push(place);
    else runs.push([place]);
  }
  return runs;
}

/** What the first has of both. */
const percent = (first: number, second: number) =>
  first + second > 0 ? (100 * first) / (first + second) : 50;
const within = (value: number, min: number, max: number) => Math.min(max, Math.max(min, value));
