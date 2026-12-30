/** What fdash says above a text that is edited, for every editor alike, and what the user can do about it. */
import type { NotSavedReasonDto, TextEncodingDto } from "@fdash-app/contracts";

/**
 * - `goOn`, `editHere`: this view goes on with the kept text, `discard`: the text is that of the file again;
 * - `load`: the text as somebody else left it, `keep`: the own one, as a change of the other;
 * - `toUtf8`: another encoding, `save`: once more, `retry`: whatever did not work.
 */
export type NoticeAct = "goOn" | "editHere" | "discard" | "load" | "keep" | "toUtf8" | "save" | "retry";

export type TextNotice =
  /** The file cannot be opened. `why` of the core; without it the core was not reached. */
  | { readonly is: "notOpened"; readonly why?: string | undefined }
  | { readonly is: "tooLarge" }
  /** The file cannot be changed there. `since`: unsaved changes are kept of it all the same, the last one from then. */
  | { readonly is: "readOnly"; readonly since?: number }
  /** Unsaved changes from another time, the last one from `since`. */
  | { readonly is: "otherTime"; readonly since: number }
  /** Another view edits it. */
  | { readonly is: "elsewhere" }
  /** Another program wrote the file, or cannot be told from one. */
  | { readonly is: "changed"; readonly canKeep: boolean }
  /** Another view went on with the file, and here is something that it does not have. */
  | { readonly is: "taken" }
  /** The user discarded the changes in another view. */
  | { readonly is: "discarded" }
  /** Letters that the encoding lacks. */
  | { readonly is: "lacking"; readonly letters: readonly string[]; readonly encoding: TextEncodingDto }
  /** The text is longer than what fdash keeps. */
  | { readonly is: "tooLong" }
  /** A replacement would have made the text longer than one can be that is kept. */
  | { readonly is: "notReplaced" }
  /** What is typed is only in this page: fdash is not reached, or refuses it (`why`). */
  | { readonly is: "notKept"; readonly why?: string | undefined }
  | { readonly is: "notSaved"; readonly reason: NotSavedReasonDto; readonly why?: string | undefined }
  /** The file has unsaved changes of an editor that does not show it as text. */
  | { readonly is: "ofBytes" }
  /** There is no such file to open. */
  | { readonly is: "notThere" }
  /** The file is not there any more. `canSave`: a save makes it again, as the core has its changes. */
  | { readonly is: "gone"; readonly canSave: boolean };

const ACTS: Readonly<Record<TextNotice["is"], readonly NoticeAct[]>> = {
  notOpened: ["retry"],
  tooLarge: [],
  readOnly: [],
  otherTime: ["goOn", "discard"],
  elsewhere: ["editHere"],
  changed: ["load", "keep"],
  taken: ["load", "keep"],
  discarded: ["load", "keep"],
  lacking: ["toUtf8"],
  tooLong: [],
  notReplaced: [],
  notKept: ["retry"],
  notSaved: ["save"],
  ofBytes: ["retry"],
  notThere: ["retry"],
  gone: ["retry"],
};

export function actsOf(notice: TextNotice): readonly NoticeAct[] {
  if (notice.is === "readOnly" && notice.since !== undefined) return ["discard"];
  if (notice.is === "changed" && !notice.canKeep) return ["load"];
  return notice.is === "gone" && notice.canSave ? ["save"] : ACTS[notice.is];
}
