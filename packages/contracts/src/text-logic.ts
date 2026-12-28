/**
 * What the web app and the text logic tell each other (`rust/shared/text-web`, WebAssembly, ADR-0058).
 * The Rust types are made from this; bytes and the lines of a block go beside it.
 */

import { z } from "zod";
import { TextEncodingSchema } from "./http/text-scans.ts";
import {
  ScreenTextActSchema,
  ScreenTextLineSchema,
  ScreenTextNewsSchema,
  screenTextElement,
} from "./screens/screen-text.ts";

export const TextOptionsSchema = z.object({
  wordWrap: z.boolean(),
  lineNumbers: z.boolean(),
  /** A line is cut when it has more bytes than this; absent: than the logic takes by itself. */
  breakLinesAfter: screenTextElement.shape.breakLinesAfter,
});
export type TextOptionsDto = z.infer<typeof TextOptionsSchema>;

const count = z.int().nonnegative();

/** A character of the loaded text: a line of a block, and units of UTF-16 in that line. */
export const TextSpotSchema = z.object({ block: count, line: count, unit: count });
export type TextSpotDto = z.infer<typeof TextSpotSchema>;

/** From one character up to but not including another. */
export const TextSpanSchema = z.object({ from: TextSpotSchema, to: TextSpotSchema });
export type TextSpanDto = z.infer<typeof TextSpanSchema>;

/** What the page did or got. */
export const TextToldSchema = z.discriminatedUnion("tell", [
  /** The first one: the file, or `null` for a text in memory, the byte where it was left, and the encoding that was chosen. */
  z.object({
    tell: z.literal("open"),
    path: z.string().nullable(),
    byte: count,
    options: TextOptionsSchema,
    encoding: TextEncodingSchema.nullable(),
  }),
  /** The text in memory is another one now: all of it is read again. */
  z.object({ tell: z.literal("replaced") }),
  z.object({ tell: z.literal("options"), options: TextOptionsSchema }),
  /** The user chose the encoding; `null`: the one that the bytes of the file tell. */
  z.object({ tell: z.literal("encoding"), encoding: TextEncodingSchema.nullable() }),
  /** What is looked for; `null`: the search is over. */
  z.object({ tell: z.literal("search"), text: z.string().nullable(), matchCase: z.boolean() }),
  /** Whether the end stays in view while the text grows. */
  z.object({ tell: z.literal("follow"), isOn: z.boolean() }),
  /** What a plugin does with its text. */
  z.object({ tell: z.literal("act"), act: ScreenTextActSchema }),
  /** From the first row that is seen to the one behind the last. */
  z.object({ tell: z.literal("seen"), span: TextSpanSchema }),
  z.object({ tell: z.literal("selected"), span: TextSpanSchema.nullable() }),
  /** A finger began to scroll, or it and its momentum ended. */
  z.object({ tell: z.literal("touched"), isTouched: z.boolean() }),
  /** The thumb of the bar is held at this part of its way, or let go. */
  z.object({ tell: z.literal("bar"), position: z.number().nullable() }),
  /** Reads again what could not be read. */
  z.object({ tell: z.literal("retry") }),
  /** A key that may scroll or select; answered with `TextKeyDoneSchema`. */
  z.object({ tell: z.literal("key"), chord: z.string() }),
  /** The text goes out of sight. */
  z.object({ tell: z.literal("left") }),
  z.object({ tell: z.literal("token"), token: z.string(), seconds: count }),
  z.object({ tell: z.literal("noToken"), message: z.string() }),
  /** The head of the answer to a question; its bytes follow. */
  z.object({
    tell: z.literal("answer"),
    id: count,
    status: count,
    contentRange: z.string().nullable(),
    lastModified: z.string().nullable(),
  }),
  z.object({ tell: z.literal("answered"), id: count }),
  z.object({ tell: z.literal("notAnswered"), id: count, message: z.string() }),
]);
export type TextToldDto = z.infer<typeof TextToldSchema>;

/** What became of a key: it is not for the text, it is done, or the browser scrolls. */
export const TextKeyDoneSchema = z.enum(["notMine", "done", "scroll"]);
export type TextKeyDoneDto = z.infer<typeof TextKeyDoneSchema>;

/** What the page has to do. */
export const TextAskSchema = z.discriminatedUnion("ask", [
  /** Reads a stream route; `range` is the header of that name. */
  z.object({
    ask: z.literal("read"),
    id: count,
    path: z.string(),
    query: z.record(z.string(), z.string()),
    range: z.string().nullable(),
  }),
  z.object({ ask: z.literal("cancel"), id: count }),
  /** The token for the scans of the file. */
  z.object({ ask: z.literal("token") }),
]);
export type TextAskDto = z.infer<typeof TextAskSchema>;

/**
 * What is said about a text. Each app has the words in its dictionary, under `textViewer.said` and this name; numbers and
 * sizes are written as the app writes them everywhere.
 */
export const TextSaidKeySchema = z.enum([
  "position",
  "line",
  "changed",
  "readFailed",
  "readTooShort",
  "changesTooFast",
  "binary",
  "notUtf8",
  "broken",
  "startedAnew",
  "cannotRead",
  "tooMuchToCopy",
  "copyAgain",
  "countingLines",
  "countingLinesAt",
  "linesNotCounted",
]);
export type TextSaidKeyDto = z.infer<typeof TextSaidKeySchema>;

/** What goes into a text. */
export const TextValueSchema = z.discriminatedUnion("is", [
  z.object({ is: z.literal("count"), count }),
  z.object({ is: z.literal("size"), bytes: count }),
  /** Written as it is: why something failed. */
  z.object({ is: z.literal("text"), text: z.string() }),
]);
export type TextValueDto = z.infer<typeof TextValueSchema>;

export const TextSaidSchema = z.object({
  key: TextSaidKeySchema,
  values: z.record(z.string(), TextValueSchema),
});
export type TextSaidDto = z.infer<typeof TextSaidSchema>;

export const TextBarViewSchema = z.object({
  /** From 0 to 1. */
  position: z.number(),
  /** What the position is called while the thumb is held. */
  label: TextSaidSchema.nullable(),
});
export type TextBarViewDto = z.infer<typeof TextBarViewSchema>;

export const TextNoteViewSchema = z.object({
  said: TextSaidSchema,
  /** With a way to try again. */
  isFailure: z.boolean(),
});
export type TextNoteViewDto = z.infer<typeof TextNoteViewSchema>;

/** An encoding with its name. */
export const TextEncodingChoiceSchema = z.object({ encoding: TextEncodingSchema, name: z.string() });
export type TextEncodingChoiceDto = z.infer<typeof TextEncodingChoiceSchema>;

/** Shown where the user may want to read a file in another encoding. */
export const TextEncodingViewSchema = z.object({
  /** The one the text is read in. */
  encoding: TextEncodingSchema,
  /** The one that was chosen; `null` when it was found out. */
  chosen: TextEncodingSchema.nullable(),
  choices: z.array(TextEncodingChoiceSchema),
});
export type TextEncodingViewDto = z.infer<typeof TextEncodingViewSchema>;

/** All that is around the lines. */
export const TextFrameSchema = z.object({
  /** Where the reader is, in up to two parts. */
  place: z.array(TextSaidSchema),
  note: TextNoteViewSchema.nullable(),
  /** `null` when there is no doubt about it. */
  encoding: TextEncodingViewSchema.nullable(),
  /** The columns of the numbers; 0 without them. */
  numberColumns: count,
  /** The bar of a file that is not loaded whole; the drawing knows itself where it is in any other. */
  bar: TextBarViewSchema.nullable(),
});
export type TextFrameDto = z.infer<typeof TextFrameSchema>;

export const TextShowSchema = z.object({
  place: TextSpanSchema.nullable(),
  /** All of the place is to be seen sideways too. */
  isAcross: z.boolean(),
  /** At which part of the height of the view: 0 at its top, 1 at its bottom. */
  fraction: z.number(),
  /** It stays where it is when it is seen already. */
  isSeenEnough: z.boolean(),
});
export type TextShowDto = z.infer<typeof TextShowSchema>;

export const TextBlockSchema = z.object({
  id: count,
  /** How many lines of the file begin before it, when that is known. */
  before: count.nullable(),
});
export type TextBlockDto = z.infer<typeof TextBlockSchema>;

export const TextArrivalSchema = z.discriminatedUnion("came", [
  z.object({ came: z.literal("there"), at: ScreenTextLineSchema }),
  /** `reason` is absent when something else ended the way there. */
  z.object({ came: z.literal("nowhere"), reason: z.string().optional() }),
]);
export type TextArrivalDto = z.infer<typeof TextArrivalSchema>;

export const TextViewSchema = z.object({
  asks: z.array(TextAskSchema),
  /** When there is something to do without an answer or an act of the user. */
  wake: count.nullable(),
  /** The place that is kept with the tab. */
  byte: count,
  blocks: z.array(TextBlockSchema),
  /** Whether the first loaded line is the first of the file. */
  isBeginning: z.boolean(),
  /** What is to be brought into view, said once. */
  show: TextShowSchema.nullable(),
  wordWrap: z.boolean(),
  frame: TextFrameSchema,
  /** For the plugin whose text it is; `null` until something is seen. */
  news: ScreenTextNewsSchema.nullable(),
  /** What came of the last act `goToLine`, said once. */
  arrival: TextArrivalSchema.nullable(),
  selected: TextSpanSchema.nullable(),
  current: TextSpanSchema.nullable(),
  found: z.array(TextSpanSchema),
});
export type TextViewDto = z.infer<typeof TextViewSchema>;
