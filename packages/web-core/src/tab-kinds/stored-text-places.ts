/** Where the texts of a described screen were left, as a tab keeps it. */
import { type VfsPathDto, VfsPathSchema } from "@fdash-app/contracts";
import { isRecord } from "../workspace/is-record.ts";

export interface TextPlace {
  /** The element that showed the text: its id is its place in the drawing, or its key, and the same when the screen is opened again. */
  readonly element: string;
  /** The file; `null` for a text of the plugin's own in a screen without a file. */
  readonly path: VfsPathDto | null;
  readonly byte: number;
}

const MOST_PLACES = 20;

const isOf = (one: Pick<TextPlace, "element" | "path">) => {
  const path = JSON.stringify(one.path);
  return (other: TextPlace) => other.element === one.element && JSON.stringify(other.path) === path;
};

/** 0 for a text that was not there. */
export const byteIn = (places: readonly TextPlace[], of: Pick<TextPlace, "element" | "path">): number =>
  places.find(isOf(of))?.byte ?? 0;

/** The same for a file, whichever element showed it last. */
export function lastByteIn(places: readonly TextPlace[], path: VfsPathDto): number {
  const file = JSON.stringify(path);
  return places.findLast((place) => JSON.stringify(place.path) === file)?.byte ?? 0;
}

/** Those left longest ago are forgotten. */
export function withTextPlace(places: readonly TextPlace[], place: TextPlace): readonly TextPlace[] {
  const isSame = isOf(place);
  return [...places.filter((other) => !isSame(other)), place].slice(-MOST_PLACES);
}

/** What was stored of them; the rest of the tab is good without. */
export function decodeTextPlaces(raw: unknown): { readonly texts?: readonly TextPlace[] } {
  if (!Array.isArray(raw)) return {};
  const texts = raw.filter(isRecord).flatMap(({ element, path, byte }) => {
    const read = VfsPathSchema.nullable().safeParse(path);
    const isPlace = typeof element === "string" && typeof byte === "number" && Number.isSafeInteger(byte);
    return isPlace && read.success ? [{ element, path: read.data, byte }] : [];
  });
  return texts.length === 0 ? {} : { texts };
}
