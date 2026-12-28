import type { Part } from "./part.ts";

/** One of the two arrangements of a `ui.byRoom`, by its id. */
interface Side {
  readonly byRoom: string;
  readonly side: "wide" | "narrow";
}

interface Place {
  readonly id: string;
  readonly sides: readonly Side[];
}

/** Two places that are never drawn together: they stand in different arrangements of the same `ui.byRoom`. */
const areApart = (one: readonly Side[], other: readonly Side[]) =>
  one.some(({ byRoom, side }) => other.some((its) => its.byRoom === byRoom && its.side !== side));

/**
 * Knows the parts inside a `ui.byRoom`, so that a part that stands in both arrangements is one element: with its value, what is typed
 * into it and its focus. It is the same part when it has the same `key`, wherever it stands in them, or when the author put the same
 * object into both.
 */
export class Arrangements {
  readonly #outermost: string;
  #sides: readonly Side[] = [];
  readonly #places = new Map<Part | string, Place[]>();

  constructor(outermost: string) {
    this.#outermost = outermost;
  }

  in<T>(side: Side, describe: () => T): T {
    const before = this.#sides;
    this.#sides = [...before, side];
    try {
      return describe();
    } finally {
      this.#sides = before;
    }
  }

  /** The id of a part whose place would give it `own`, and whether it was described before for another arrangement. */
  place(
    part: Part,
    key: string | undefined,
    own: string,
  ): { readonly id: string; readonly isAgain: boolean } {
    const sides = this.#sides;
    const known = this.#places.get(key ?? part) ?? [];
    const isApart = known.every((place) => areApart(place.sides, sides));
    if (key !== undefined && !isApart)
      throw new Error(`Two parts of one arrangement in ui.byRoom have the key '${key}'`);
    const [first] = known;
    const isAgain = first !== undefined && isApart;
    const id = isAgain ? first.id : key === undefined ? own : `${this.#outermost}.:${key}`;
    this.#places.set(key ?? part, [...known, { id, sides }]);
    return { id, isAgain };
  }
}
