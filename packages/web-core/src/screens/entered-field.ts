import type { ScreenDescription } from "./description.ts";
import { detailsPlaces } from "./field-places.ts";
import type { ShownFile } from "./shown-file.ts";
import { isForThese } from "./steps-ahead.ts";
import type { Entered, GoneTo } from "./unstored.ts";

/** Enter in a field of the details before they show the record it is for. */
export class EnteredField {
  readonly #place: string;
  readonly #goneTo: GoneTo;
  readonly #record: string | undefined;
  /** Whom what is typed next is for. */
  readonly next: Entered = {};

  constructor(screen: ScreenDescription, place: string, goneTo: GoneTo) {
    this.#place = place;
    this.#goneTo = goneTo;
    this.#record = detailsPlaces(screen).recordOf.get(place);
  }

  /**
   * Its turn has come. Answers the Enter in the field as it is now, if it is there. `began`: the drawing it was meant in, which counts
   * where a viewer shows another file by now.
   */
  said(screen: ScreenDescription, began: number, shownFile: ShownFile) {
    const { idAt, recordOf } = detailsPlaces(screen);
    if (isForThese({ goneTo: this.#goneTo, place: this.#place, record: this.#record }, screen))
      this.next.record = recordOf.get(this.#place);
    const id = idAt.get(this.#place);
    return id === undefined
      ? undefined
      : ({ type: "submit", id, seen: shownFile.isAfter(began) ? began : screen.version } as const);
  }
}
