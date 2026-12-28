/** Where the texts of a described screen were left, as a tab keeps it. */
import {
  type TextEncodingDto,
  TextEncodingSchema,
  type VfsPathDto,
  VfsPathSchema,
} from "@fdash-app/contracts";
import { isRecord } from "../workspace/is-record.ts";

/** The text of an element in a described screen. */
export interface TextPlaceOf {
  /** The element that showed the text: its id is its place in the drawing, or its key, and the same when the screen is opened again. */
  readonly element: string;
  /** The file; `null` for a text of the plugin's own in a screen without a file. */
  readonly path: VfsPathDto | null;
}

/** How a text was left. */
export interface LeftText {
  readonly byte: number;
  /** The encoding that the user chose, `null`: the one that the bytes tell; without it the user chose nothing. */
  readonly encoding?: TextEncodingDto | null;
}

export interface TextPlace extends TextPlaceOf, LeftText {}

const MOST_PLACES = 20;

const isOf = (one: TextPlaceOf) => {
  const path = JSON.stringify(one.path);
  return (other: TextPlace) => other.element === one.element && JSON.stringify(other.path) === path;
};

/** At its beginning for a text that was not there. */
export const leftIn = (places: readonly TextPlace[], of: TextPlaceOf): LeftText =>
  places.find(isOf(of)) ?? { byte: 0 };

/** The same for a file, whichever element showed it last. */
export function lastLeftIn(places: readonly TextPlace[], path: VfsPathDto): LeftText {
  const file = JSON.stringify(path);
  return places.findLast((place) => JSON.stringify(place.path) === file) ?? { byte: 0 };
}

/** What `left` does not name stays as it was. The texts left longest ago are forgotten. */
export function withTextPlace(
  places: readonly TextPlace[],
  of: TextPlaceOf,
  left: Partial<LeftText>,
): readonly TextPlace[] {
  const isSame = isOf(of);
  const place = { ...leftIn(places, of), ...of, ...left };
  return [...places.filter((other) => !isSame(other)), place].slice(-MOST_PLACES);
}

/** What was stored of them; the rest of the tab is good without. */
export function decodeTextPlaces(raw: unknown): { readonly texts?: readonly TextPlace[] } {
  if (!Array.isArray(raw)) return {};
  const texts = raw.filter(isRecord).flatMap(({ element, path, byte, encoding }) => {
    const read = VfsPathSchema.nullable().safeParse(path);
    const chosen = TextEncodingSchema.nullable().safeParse(encoding);
    const isPlace = typeof element === "string" && typeof byte === "number" && Number.isSafeInteger(byte);
    return isPlace && read.success
      ? [{ element, path: read.data, byte, ...(chosen.success ? { encoding: chosen.data } : {}) }]
      : [];
  });
  return texts.length === 0 ? {} : { texts };
}
