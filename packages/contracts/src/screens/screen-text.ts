/**
 * A text in a described screen (ADR-0058, ADR-0060): the element, what the plugin does with its view, and what the view tells.
 * The user interface reads, searches and follows the text; its bytes never pass through the plugin.
 */
import { z } from "zod";
import { VfsPathSchema } from "../common.ts";
import { TextEncodingSchema } from "../http/text-scans.ts";
import { ScreenElementIdSchema } from "./screen-element-id.ts";
import { SCREEN_LIMITS } from "./screen-limits.ts";

const byte = z.int().nonnegative();
const Percent = z.int().min(0).max(100).optional();

/** Bytes of the original file, from the first up to but not including the last. */
export const ScreenTextRangeSchema = z.object({ from: byte, to: byte });

/** Which text a view shows. */
export const ScreenTextSourceSchema = z.discriminatedUnion("from", [
  z.object({
    from: z.literal("file"),
    path: VfsPathSchema,
    /** The plugin closed it: what is loaded stays, and nothing more is read. */
    closed: z.literal(true).optional(),
    /** The encoding the plugin reads it in; without it fdash finds it out. The user may choose another one. */
    encoding: TextEncodingSchema.optional(),
  }),
  /** A text of the plugin's own, at most `SCREEN_LIMITS.ownTextBytes` in UTF-8. */
  z.object({ from: z.literal("own"), text: z.string().max(SCREEN_LIMITS.ownTextBytes) }),
]);

export const ScreenTextEncodingSchema = z.enum(["automatic", ...TextEncodingSchema.options]);

/** A text to scroll, select and copy in, of any size. It has a height of its own, as a table has. */
export const screenTextElement = z.object({
  type: z.literal("textView"),
  id: ScreenElementIdSchema,
  label: z.string().max(SCREEN_LIMITS.label),
  /** The name that the author gave it, by which a `focus` finds it. */
  key: z.string().max(SCREEN_LIMITS.key).optional(),
  /** Names the view in the call and the message `textView`, wherever its element stands. */
  view: z.int().positive(),
  source: ScreenTextSourceSchema,
  wrap: z.literal(true).optional(),
  lineNumbers: z.literal(true).optional(),
  /**
   * A line of more bytes is broken there, also without `wrap`: 2 KiB when absent. What is seen of a line is laid out whole, so with
   * more a long line scrolls slower.
   */
  breakLinesAfter: z.int().min(SCREEN_LIMITS.brokenLineLeast).max(SCREEN_LIMITS.brokenLineMost).optional(),
  /**
   * The encoding that the user chose, where the plugin offers the choice: `automatic` lets fdash find it out. The plugin then also says
   * when it was only guessed (`hasGuessedEncoding`). Without it fdash offers the choice above the text while the encoding is in doubt.
   */
  encoding: ScreenTextEncodingSchema.optional(),
  /** The end stays in view while the text grows, unless the user scrolls up. */
  follow: z.literal(true).optional(),
  /**
   * What is looked for. When it changes in a small text, the view goes to the next match by itself; a large text, and one that opens
   * with it, waits for `findNext` or `findMatch`. Once a match was gone to, those in view are marked. An empty `text` finds nothing;
   * without `search` the search is over, and what it found last is selected.
   */
  search: z
    .object({ text: z.string().max(SCREEN_LIMITS.text), matchCase: z.literal(true).optional() })
    .optional(),
});

/**
 * Where the user is in the text of a view, in the words of the user interface, which keeps up with the scrolling by itself: how far and
 * of what size, or the line at the top. Empty while the view is not on the screen.
 */
export const screenTextPlaceElement = z.object({
  type: z.literal("textPlace"),
  id: ScreenElementIdSchema,
  view: z.int().positive(),
});

/** What a plugin does once with a view (the call `textView`). */
export const ScreenTextActSchema = z.discriminatedUnion("do", [
  z.object({ do: z.literal("findNext") }),
  z.object({ do: z.literal("findPrevious") }),
  /** What is searched or counted ends, also the lines on the way to one; what was found stays. */
  z.object({ do: z.literal("stopSearch") }),
  /** The first match is 1; the last one for a larger number. */
  z.object({ do: z.literal("findMatch"), number: z.int().positive() }),
  z.object({ do: z.literal("goTo"), byte }),
  /** The first line is 1; the last one for a larger number. Answered with `ScreenTextLineSchema` once the view is there. */
  z.object({ do: z.literal("goToLine"), line: z.int().positive() }),
  z.object({ do: z.literal("goToEnd") }),
  /** `null`: nothing is selected any more. */
  z.object({ do: z.literal("select"), range: ScreenTextRangeSchema.nullable() }),
]);

/**
 * What a button or Enter in a field does with a view of the screen. The user interface does it itself, once the plugin has answered what
 * the user did before, and the plugin hears nothing of it.
 */
export const ScreenKeyActSchema = z.object({
  view: z.int().positive(),
  /** Those from `save` on are of a `textEdit` alone. */
  do: z.enum([
    "findNext",
    "findPrevious",
    "stopSearch",
    "goToEnd",
    "save",
    "undo",
    "redo",
    "toUtf8",
    "replace",
    "replaceAll",
  ]),
  /** With `save`: without the preview, for a plugin with `permissions.changes: "direct"`. */
  directly: z.literal(true).optional(),
});

/** The line that was gone to. `lines`: how many the text has, once all of them were counted, which is always so at the last one. */
export const ScreenTextLineSchema = z.object({
  line: z.int().positive(),
  lines: z.int().nonnegative().optional(),
});

/** How the search of a view goes. */
export const ScreenTextSearchSchema = z.discriminatedUnion("state", [
  /** It is searched once `findNext` or another act asks for it. */
  z.object({ state: z.literal("waiting") }),
  /** `percent`: how far it is, once that is known. */
  z.object({ state: z.literal("searching"), percent: Percent }),
  /** One was gone to. `count`: how many there are, `number`: which of them it is, both once they are known; until then `percent` of the counting. */
  z.object({
    state: z.literal("found"),
    number: z.int().positive().optional(),
    count: z.int().nonnegative().optional(),
    percent: Percent,
    /** The counting was stopped, so there will be no `count`. */
    isUncounted: z.literal(true).optional(),
  }),
  z.object({ state: z.literal("notFound") }),
  /** It was stopped before a match was found. */
  z.object({ state: z.literal("stopped") }),
  z.object({ state: z.literal("failed"), reason: z.string() }),
]);

/** Told while the lines before one that is gone to are counted, when that takes long. */
export const ScreenTextCountingSchema = z.object({ percent: Percent });

/** How a view is now, once something of its text is seen. */
export const ScreenTextNewsSchema = z.object({
  /** The first byte in view, once the text stands still. */
  place: byte,
  /** The number of the line at the top, while line numbers are shown and it is known. */
  line: z.int().positive().optional(),
  selection: ScreenTextRangeSchema.optional(),
  search: ScreenTextSearchSchema.optional(),
  counting: ScreenTextCountingSchema.optional(),
  /** The size of the text in bytes; of the one that is shown when the file is another one now. */
  size: byte,
  encoding: TextEncodingSchema,
  /** The user or the plugin chose it. */
  hasChosenEncoding: z.literal(true).optional(),
  /** fdash guessed it from the letters: no mark names it, it is not UTF-8, and nobody chose it. */
  hasGuessedEncoding: z.literal(true).optional(),
  /** It looks like no text at all. */
  isBinary: z.literal(true).optional(),
  /** Some of the bytes near the view are no text in this encoding. */
  hasBroken: z.literal(true).optional(),
  /** It is loaded whole, so what is typed is searched by itself. */
  isSmall: z.literal(true).optional(),
});

export type ScreenTextEncoding = z.infer<typeof ScreenTextEncodingSchema>;
export type ScreenTextRange = z.infer<typeof ScreenTextRangeSchema>;
export type ScreenTextSource = z.infer<typeof ScreenTextSourceSchema>;
export type ScreenTextAct = z.infer<typeof ScreenTextActSchema>;
export type ScreenKeyAct = z.infer<typeof ScreenKeyActSchema>;
export type ScreenTextLine = z.infer<typeof ScreenTextLineSchema>;
export type ScreenTextSearch = z.infer<typeof ScreenTextSearchSchema>;
export type ScreenTextCounting = z.infer<typeof ScreenTextCountingSchema>;
export type ScreenTextNews = z.infer<typeof ScreenTextNewsSchema>;
