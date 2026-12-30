import type { ScreenTextEncoding } from "@fdash-app/contracts";
import { innerView } from "./any-text-view.ts";
import { isEncoding } from "./encodings.ts";
import { describe, keyed, type Part, type PartOptions } from "./part.ts";
import type { TextEdit } from "./text-edit.ts";
import { type Given, isOn, read, searchOf, type TextViewOptions } from "./text-view-part.ts";
import { defined, flag } from "./wire.ts";

export interface TextEditOptions extends PartOptions, Pick<TextViewOptions, "label" | "wrap"> {
  /** It is only read. What is not saved yet stays editable until it is. */
  readonly readOnly?: Given<boolean> | undefined;
  /**
   * What the file is read in, such as what the user chose in a `ui.select` of `encodings()`; without it fdash finds it out. Another one
   * opens the file anew, once nothing is unsaved: `isChanged` says when to disable the choice.
   */
  readonly encoding?: Given<ScreenTextEncoding> | undefined;
  /** What is looked for. When it changes the next match is selected. Without `search` the search is over. */
  readonly search?: TextViewOptions["search"];
}

/**
 * The text of a file to edit; it fills the room there is, as a table does. fdash says above it what the user has to know or decide: that
 * another window edits it, that the file changed meanwhile, that a letter does not exist in its encoding.
 */
export function textEditPart(edit: TextEdit, options: TextEditOptions): Part<"textEdit"> {
  const { label, wrap, readOnly, encoding, search } = options;
  const { text } = innerView(edit);
  const chosen = encoding === undefined ? undefined : read(encoding, isEncoding);
  const shown = { wrap: flag(isOn(wrap)), readOnly: flag(isOn(readOnly)), search: searchOf(search) };
  return {
    type: "textEdit",
    ...keyed(options),
    [describe]: (id, to) => {
      const source = text.source();
      // `textEdit` takes no other.
      if (source.from !== "file") return;
      const own = chosen === undefined ? source.encoding : chosen === "automatic" ? undefined : chosen;
      to.add({
        type: "textEdit",
        id,
        label,
        view: to.view(edit, id),
        path: source.path,
        ...defined({ ...shown, encoding: own }),
      });
    },
  };
}
