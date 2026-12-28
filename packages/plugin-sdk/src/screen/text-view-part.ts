import { describe, keyed, type Part, type PartOptions } from "./part.ts";
import { putRight, type State } from "./state.ts";
import { innerView, type TextView } from "./text-view.ts";
import { defined, flag } from "./wire.ts";

/** A value, or the state that has it. The element only reads the state. */
type Given<T> = T | State<T>;

export interface TextViewOptions extends PartOptions {
  /** What a screen reader calls it. */
  readonly label: string;
  /** Breaks long lines; else they are scrolled. */
  readonly wrap?: Given<boolean> | undefined;
  readonly lineNumbers?: Given<boolean> | undefined;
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
  const { label, wrap, lineNumbers, follow, search } = options;
  const { text } = innerView(view);
  const shown = {
    wrap: flag(isOn(wrap)),
    lineNumbers: flag(isOn(lineNumbers)),
    follow: flag(isOn(follow)),
    search: search && {
      text: read(search.text, (value) => typeof value === "string"),
      ...defined({ matchCase: flag(isOn(search.matchCase)) }),
    },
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

/** Where the user is in the text of a view: how far, or the line at the top. fdash says it while the user scrolls, without the plugin. */
export const textPlacePart = (view: TextView, options: PartOptions = {}): Part<"textPlace"> => {
  innerView(view);
  return {
    type: "textPlace",
    ...keyed(options),
    [describe]: (id, to) => to.add({ type: "textPlace", id, view: to.numberOf(view) }),
  };
};

const isOn = (given: Given<boolean> | undefined) =>
  given === undefined ? undefined : read<boolean>(given, (value) => typeof value === "boolean");

/** What a state has, where the element can show it. */
function read<T extends boolean | string>(given: Given<T>, canShow: (value: unknown) => boolean): T {
  if (typeof given !== "object") return given;
  putRight(given, canShow);
  return given.get();
}
