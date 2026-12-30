import { SCREEN_LIMITS, type ScreenTextEncoding } from "@fdash-app/contracts";
import { type AnyTextView, innerView, whole } from "./any-text-view.ts";
import { isEncoding } from "./encodings.ts";
import { describe, keyed, type Part, type PartOptions } from "./part.ts";
import { putRight, type State } from "./state.ts";
import type { TextView } from "./text-view.ts";
import { defined, flag } from "./wire.ts";

/** A value, or the state that has it. The element only reads the state. */
export type Given<T> = T | State<T>;

export interface TextViewOptions extends PartOptions {
  /** What a screen reader calls it. */
  readonly label: string;
  /** Breaks long lines; else they are scrolled. */
  readonly wrap?: Given<boolean> | undefined;
  readonly lineNumbers?: Given<boolean> | undefined;
  /**
   * A line of more bytes is broken there, also without `wrap`: from 1,024 to 16,384, and 2,048 when absent. With more, very long lines
   * scroll slower. It throws a `RangeError` for another number.
   */
  readonly breakLinesAfter?: Given<number> | undefined;
  /**
   * What the user chose in a `ui.select` of `encodings()`. Give it for a file, so that another encoding can be chosen when fdash guessed
   * wrong; `text.isEncodingGuessed` says when it may have. Without it fdash itself offers the choice above the text while the encoding
   * is in doubt.
   */
  readonly encoding?: Given<ScreenTextEncoding> | undefined;
  /** Begins at the end, and stays there while the file grows, unless the user scrolls up. */
  readonly follow?: Given<boolean> | undefined;
  /**
   * What is looked for. When it changes in a small text (`isSmall`), the view goes to the next match by itself; a large one waits for
   * `findNext`. Nothing is found for an empty `text`; without `search` the search is over, and the last match is selected.
   */
  readonly search?:
    | { readonly text: Given<string>; readonly matchCase?: Given<boolean> | undefined }
    | undefined;
}

/** What stands on the screen: the text of a view, to scroll, select and copy in. It fills the room there is, as a table does. */
export function textViewPart(view: TextView, options: TextViewOptions): Part<"textView"> {
  const { label, wrap, lineNumbers, breakLinesAfter, encoding, follow, search } = options;
  const { text } = innerView(view);
  const shown = {
    wrap: flag(isOn(wrap)),
    lineNumbers: flag(isOn(lineNumbers)),
    breakLinesAfter: breakLinesAfter === undefined ? undefined : lengthOf(breakLinesAfter),
    encoding: encoding === undefined ? undefined : read(encoding, isEncoding),
    follow: flag(isOn(follow)),
    search: searchOf(search),
  };
  return {
    type: "textView",
    ...keyed(options),
    [describe]: (id, to) =>
      to.add({
        type: "textView",
        id,
        label,
        view: to.view(view, id),
        source: text.source(),
        ...defined(shown),
      }),
  };
}

/**
 * Where the user is in the text of a view: how far, or the line at the top, and in one to edit the line and column of the cursor. fdash says
 * it by itself, without the plugin.
 */
export const textPlacePart = (view: AnyTextView, options: PartOptions = {}): Part<"textPlace"> => {
  innerView(view);
  return {
    type: "textPlace",
    ...keyed(options),
    [describe]: (id, to) => to.add({ type: "textPlace", id, view: to.numberOf(view) }),
  };
};

export const searchOf = (search: TextViewOptions["search"]) =>
  search && {
    text: read(search.text, (value) => typeof value === "string"),
    ...defined({ matchCase: flag(isOn(search.matchCase)) }),
  };

export const isOn = (given: Given<boolean> | undefined) =>
  given === undefined ? undefined : read<boolean>(given, (value) => typeof value === "boolean");

function lengthOf(given: Given<number>): number {
  const { brokenLineLeast, brokenLineMost } = SCREEN_LIMITS;
  const length = read<number>(given, (value) => typeof value === "number");
  return whole("`breakLinesAfter`", length, brokenLineLeast, brokenLineMost);
}

/** What a state has, where the element can show it. */
export function read<T extends boolean | string | number>(
  given: Given<T>,
  canShow: (value: unknown) => boolean,
): T {
  if (typeof given !== "object") return given;
  putRight(given, canShow);
  return given.get();
}
