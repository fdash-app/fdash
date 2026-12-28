import type { VfsPathDto } from "@fdash-app/contracts";

interface Last {
  readonly view: number;
  /** The file that the viewer shows, as text. */
  readonly around: string;
  /** What the tab keeps for the element is the place of this view. */
  isPlaceOf: boolean;
}

let count = 0;

/**
 * Which view each element of an opened screen showed last. A text of the plugin's own has no name, so the place that a tab keeps for
 * it is only known by the element: it is that of the first view there after the screen was opened or a viewer went to another
 * file. A later one is another text.
 */
export class ShownViews {
  /** Another one for each time that a screen is opened, as the plugin counts its views from the beginning then. */
  readonly number: number;
  readonly #last = new Map<string, Last>();

  constructor() {
    count += 1;
    this.number = count;
  }

  /** The element shows a view now. Answers whether the kept place is its. */
  show(element: string, view: number, file: VfsPathDto | null): boolean {
    const around = JSON.stringify(file);
    const before = this.#last.get(element);
    if (before?.view === view && before.around === around) return before.isPlaceOf;
    const isPlaceOf = before?.around !== around;
    this.#last.set(element, { view, around, isPlaceOf });
    return isPlaceOf;
  }

  /** The place of the view that the element shows is kept from now on. */
  kept(element: string): void {
    const last = this.#last.get(element);
    if (last !== undefined) last.isPlaceOf = true;
  }
}

const opened = new WeakMap<object, ShownViews>();

/** Those of a session, which is one opening of a screen. */
export function shownViewsOf(session: object): ShownViews {
  const known = opened.get(session) ?? new ShownViews();
  opened.set(session, known);
  return known;
}
