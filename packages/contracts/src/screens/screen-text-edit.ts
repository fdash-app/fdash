/**
 * A text to edit in a described screen (ADR-0061). fdash keeps what is typed, undoes it, saves the file and says what somebody else did
 * to it; the plugin hears facts and never the text. Its view is numbered with those of `textView` and has the same call and message.
 */
import { z } from "zod";
import { VfsPathSchema } from "../common.ts";
import { TextEncodingSchema } from "../http/text-scans.ts";
import { ScreenElementIdSchema } from "./screen-element-id.ts";
import { SCREEN_LIMITS } from "./screen-limits.ts";
import { ScreenTextActSchema, ScreenTextSearchSchema } from "./screen-text.ts";

/** The text of a file to edit. It has a height of its own, as `textView` has, and is one while it cannot be edited. */
export const screenTextEditElement = z.object({
  type: z.literal("textEdit"),
  id: ScreenElementIdSchema,
  label: z.string().max(SCREEN_LIMITS.label),
  /** The name that the author gave it, by which a `focus` finds it. */
  key: z.string().max(SCREEN_LIMITS.key).optional(),
  view: z.int().positive(),
  path: VfsPathSchema,
  /** The encoding the plugin reads it in; without it fdash finds it out. */
  encoding: TextEncodingSchema.optional(),
  wrap: z.literal(true).optional(),
  /** It is only read, as a `textView`. */
  readOnly: z.literal(true).optional(),
  /** What is looked for. When it changes the next match is selected. Without `search` the search is over. */
  search: z
    .object({
      text: z.string().max(SCREEN_LIMITS.text),
      matchCase: z.literal(true).optional(),
      /** What `replace` and `replaceAll` put in the place of a match; without it they do nothing. It may be empty. */
      replacement: z.string().max(SCREEN_LIMITS.text).optional(),
    })
    .optional(),
});

/** What a plugin does once with a view (the call `textView`): those of a text that is read, and those of one that is edited. */
export const ScreenTextViewActSchema = z.discriminatedUnion("do", [
  ...ScreenTextActSchema.options,
  /**
   * Saves what is typed by now. `directly`: without the preview, for a plugin with `permissions.changes: "direct"`. How it goes
   * comes as news.
   */
  z.object({ do: z.literal("save"), directly: z.literal(true).optional() }),
  z.object({ do: z.literal("undo") }),
  z.object({ do: z.literal("redo") }),
  /** Writes the whole text as UTF-8, which has every letter. It can be undone. */
  z.object({ do: z.literal("toUtf8") }),
  /**
   * Puts the `replacement` of the search in the place of the selected match and goes to the next one; where no match is selected it goes
   * to the next one and changes nothing.
   */
  z.object({ do: z.literal("replace") }),
  /** Replaces every match, which one undo takes back. News says how many it were (`replaced`). */
  z.object({ do: z.literal("replaceAll") }),
]);

const flag = z.literal(true).optional();

const facts = {
  /** It is not the text that the file has. */
  isChanged: flag,
  isSaving: flag,
  canUndo: flag,
  canRedo: flag,
  encoding: TextEncodingSchema,
  /** Written for a new line: that which the file has most of. */
  lineEnd: z.enum(["lf", "crlf", "cr"]),
  hasMixedLineEnds: flag,
  /** Where the cursor is, both counted from 1. */
  line: z.int().positive(),
  column: z.int().positive(),
  /** In bytes, as it would be saved. */
  size: z.int().nonnegative(),
  search: ScreenTextSearchSchema.optional(),
  /** How many matches the last `replaceAll` replaced, until the text or the search changes. */
  replaced: z.int().nonnegative().optional(),
};

/** How a text to edit is now. */
export const ScreenTextEditNewsSchema = z.discriminatedUnion("state", [
  z.object({ state: z.literal("editing"), ...facts }),
  /** Another tab or window edits it, or fdash asks what is to become of unsaved changes from another time. Until then it is only read. */
  z.object({ state: z.literal("elsewhere"), ...facts }),
  /** The plugin wants it so (`readOnly`), or the file cannot be changed there. The message has the `news` of a `textView` then. */
  z.object({ state: z.literal("readOnly") }),
  /** It is larger than what can be edited, and only read, too. */
  z.object({ state: z.literal("tooLarge") }),
]);

export type ScreenTextViewAct = z.infer<typeof ScreenTextViewActSchema>;
export type ScreenTextEditNews = z.infer<typeof ScreenTextEditNewsSchema>;
