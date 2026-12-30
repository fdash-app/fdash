import type { ScreenTextEditNews, ScreenTextNews } from "@fdash-app/contracts";
import { pluginError } from "../plugin-error.ts";
import { shownText, type Text } from "../text.ts";
import type { TextEncoding } from "../text-scans.ts";
import { type AnyTextView, WaitingActs } from "./any-text-view.ts";

/**
 * Whether the text can be edited: `editing`; or it is only read, as another tab or window edits it (`elsewhere`), the screen wants it so
 * or the file cannot be changed where it is (`readOnly`), or it is larger than what fdash lets edit (`tooLarge`). fdash itself says it above the text.
 */
export type TextEditState = ScreenTextEditNews["state"];

/** What is told of a text that is there to edit. */
type Facts = Partial<Omit<Extract<ScreenTextEditNews, { state: "editing" }>, "state">>;

/**
 * A text that the user edits. fdash keeps what is typed, also when the tab or the plugin ends, undoes it, saves the file and asks when
 * somebody else changed it. The plugin says what is to be done and hears how it is, but never the text; the screen is drawn again when
 * something here changes. What is saved can be read as every file.
 */
export interface TextEdit extends AnyTextView {
  /** `undefined` until the text is there. */
  readonly state: TextEditState | undefined;
  /** It is not what the file has. */
  readonly isChanged: boolean;
  readonly isSaving: boolean;
  readonly canUndo: boolean;
  readonly canRedo: boolean;
  /** The one the file is written in. */
  readonly encoding: TextEncoding | undefined;
  /** What ends a new line: that which the file has most of. */
  readonly lineEnd: Facts["lineEnd"];
  readonly hasMixedLineEnds: boolean;
  /** Where the cursor is, counted from 1; `undefined` while the text is only read. */
  readonly line: number | undefined;
  readonly column: number | undefined;
  /** In bytes, as it would be saved. */
  readonly size: number | undefined;
  /** How many matches the last `replaceAll` replaced, until the text or the search is another one. */
  readonly replaced: number | undefined;
  /** Why the text cannot be read or was not saved, in the words that fdash shows. */
  readonly problem: string | undefined;
  /**
   * Saves what is typed by now, with the preview that every plan has. Give it to a button as it is (`edit.save`), as all that follows: fdash
   * does it at once, also while the plugin is busy or away, and disables the button itself while it would do nothing.
   */
  readonly save: () => void;
  /** Without the preview, for a plugin with `"permissions": { "changes": "direct" }`. */
  readonly saveDirectly: () => void;
  readonly undo: () => void;
  readonly redo: () => void;
  /** Writes the text as UTF-8 from the next time it is saved, which can be undone. */
  readonly toUtf8: () => void;
  /**
   * Puts the `replacement` of the search in the place of the selected match and goes to the next one; where no match is selected it goes
   * to the next one and changes nothing.
   */
  readonly replace: () => void;
  /** Replaces every match, which one undo takes back; `replaced` says how many it were. A text that would grow past what fdash keeps stays as it is, and fdash says so. */
  readonly replaceAll: () => void;
}

/** The text of a file to edit, for `ui.textEdit`. Make it once, beside the states: `const edit = textEdit(openText(file))`. */
export function textEdit(text: Text): TextEdit {
  const acts = new WaitingActs();
  const shown = shownText(text, "textEdit");
  if (shown.source().from !== "file")
    throw pluginError(
      "invalidInput",
      "textEdit takes the text of a file: an own text has nowhere to be saved",
    );
  let edit: ScreenTextEditNews | undefined;
  /** Of one that is only read. */
  let news: ScreenTextNews | undefined;
  let problem: string | undefined;
  const facts = (): Facts => (edit !== undefined && "lineEnd" in edit ? edit : {});
  const made: TextEdit = {
    get state() {
      return edit?.state;
    },
    get isChanged() {
      return facts().isChanged === true;
    },
    get isSaving() {
      return facts().isSaving === true;
    },
    get canUndo() {
      return facts().canUndo === true;
    },
    get canRedo() {
      return facts().canRedo === true;
    },
    get encoding() {
      return facts().encoding ?? news?.encoding;
    },
    get lineEnd() {
      return facts().lineEnd;
    },
    get hasMixedLineEnds() {
      return facts().hasMixedLineEnds === true;
    },
    get line() {
      return facts().line;
    },
    get column() {
      return facts().column;
    },
    get size() {
      return facts().size ?? news?.size;
    },
    get search() {
      return facts().search ?? news?.search;
    },
    get replaced() {
      return facts().replaced;
    },
    get problem() {
      return problem;
    },
    ...acts.ofAny(),
    save: acts.plain({ do: "save" }),
    saveDirectly: acts.plain({ do: "save", directly: true }),
    undo: acts.plain({ do: "undo" }),
    redo: acts.plain({ do: "redo" }),
    toUtf8: acts.plain({ do: "toUtf8" }),
    replace: acts.plain({ do: "replace" }),
    replaceAll: acts.plain({ do: "replaceAll" }),
  };
  return acts.makes(made, shown, (heard) => {
    edit = heard.edit ?? edit;
    // One that is edited has no news of a view.
    news = edit !== undefined && "lineEnd" in edit ? undefined : (heard.news ?? news);
    problem = heard.problem;
    if (heard.news !== undefined) shown.hear(heard.news);
  });
}
