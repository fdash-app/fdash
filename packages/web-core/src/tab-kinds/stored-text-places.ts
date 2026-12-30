/** Where the texts of a described screen were left, as a tab keeps it. */
import {
  IdSchema,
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
  /** The name of the view that edits it, the same after the page was loaded again, so that it goes on with what it left unsaved. */
  readonly view?: string;
}

export interface TextPlace extends TextPlaceOf, LeftText {}

const MOST_PLACES = 20;

/** Stands for any element: the place a file was left at, handed to another screen. */
const ANY_ELEMENT = "";

const isOf = (one: TextPlaceOf) => {
  const path = JSON.stringify(one.path);
  return (other: TextPlace) => other.element === one.element && JSON.stringify(other.path) === path;
};

/**
 * How the element left the text; at its beginning for a text that was not there. Where the screen took the file over from
 * another one, where it was left last: the screen before may still say its place after the switch, as it goes out of sight.
 */
export const leftIn = (places: readonly TextPlace[], of: TextPlaceOf): LeftText => {
  const own = places.find(isOf(of));
  if (own !== undefined) return own;
  const isHandedOn = of.path !== null && places.some(isOf({ ...of, element: ANY_ELEMENT }));
  return isHandedOn && of.path !== null ? lastLeftIn(places, of.path) : { byte: 0 };
};

/**
 * The places of one screen as another one, which has other elements, takes them up (an editor in a viewer's place): of
 * each file where it was left last. The shown file is marked also when nothing of it was said yet, which the screen
 * before may do after the switch. Texts of the plugin's own are not handed on.
 */
export function handedOn(places: readonly TextPlace[], shown: VfsPathDto): readonly TextPlace[] {
  const all = [{ element: ANY_ELEMENT, path: shown, byte: 0 }, ...places];
  const last = new Map(
    all.flatMap((place) =>
      place.path === null ? [] : [[JSON.stringify(place.path), { ...place, element: ANY_ELEMENT }] as const],
    ),
  );
  return [...last.values()];
}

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

/** The same places for a copy of the tab: the views in it are others, so they have no name yet. */
export function withoutViews(places: readonly TextPlace[]): readonly TextPlace[] {
  return places.map(({ view: _, ...place }) => place);
}

/** What was stored of them; the rest of the tab is good without. */
export function decodeTextPlaces(raw: unknown): { readonly texts?: readonly TextPlace[] } {
  if (!Array.isArray(raw)) return {};
  const texts = raw.filter(isRecord).flatMap(({ element, path, byte, encoding, view }) => {
    const read = VfsPathSchema.nullable().safeParse(path);
    const chosen = TextEncodingSchema.nullable().safeParse(encoding);
    const named = IdSchema.safeParse(view);
    const isPlace = typeof element === "string" && typeof byte === "number" && Number.isSafeInteger(byte);
    return isPlace && read.success
      ? [
          {
            element,
            path: read.data,
            byte,
            ...(chosen.success ? { encoding: chosen.data } : {}),
            ...(named.success ? { view: named.data } : {}),
          },
        ]
      : [];
  });
  return texts.length === 0 ? {} : { texts };
}
