/**
 * What the web app and the text logic tell each other (`rust/shared/text-web`, WebAssembly, ADR-0058).
 * The Rust types are made from this; bytes and the lines of a block go beside it.
 */

import { z } from "zod";
import { ScreenTextActSchema, ScreenTextLineSchema, ScreenTextNewsSchema } from "./screens/screen-text.ts";

export const TextToolSchema = z.enum([
  "find",
  "line",
  "numbers",
  "wrap",
  "follow",
  "retry",
  "previous",
  "next",
  "matchCase",
  "stop",
  "go",
  "close",
]);
export type TextToolDto = z.infer<typeof TextToolSchema>;

export const TextOptionSchema = z.enum(["wordWrap", "lineNumbers"]);
export type TextOptionDto = z.infer<typeof TextOptionSchema>;

export const TextOptionsSchema = z.object({
  wordWrap: z.boolean(),
  lineNumbers: z.boolean(),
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
  /**
   * The first one: the file, or `null` for a text in memory, and the byte where it was left. `hasPanels`: keys open the panels and
   * switch the options of the text viewer; without them keys only scroll and select.
   */
  z.object({
    tell: z.literal("open"),
    path: z.string().nullable(),
    byte: count,
    hasPanels: z.boolean(),
    options: TextOptionsSchema,
  }),
  /** The text in memory is another one now: all of it is read again. */
  z.object({ tell: z.literal("replaced") }),
  z.object({ tell: z.literal("options"), options: TextOptionsSchema }),
  /** What is looked for in a text of a described screen; `null`: the search is over. */
  z.object({ tell: z.literal("search"), text: z.string().nullable(), matchCase: z.boolean() }),
  /** Whether the end stays in view while the text of a described screen grows. */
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
  z.object({ tell: z.literal("tool"), tool: TextToolSchema }),
  z.object({ tell: z.literal("edited"), text: z.string() }),
  /** A key, and whether what is typed goes to the field of the panel; answered with `TextKeyDoneSchema`. */
  z.object({ tell: z.literal("key"), chord: z.string(), inField: z.boolean() }),
  /** The text goes out of sight. */
  z.object({ tell: z.literal("left") }),
  /** The option of the last `toggle` was not saved. */
  z.object({ tell: z.literal("notSaved") }),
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

/**
 * What became of a key: it is not for the text, it is done, the browser scrolls, or the field of the panel is to take the
 * focus.
 */
export const TextKeyDoneSchema = z.enum(["notMine", "done", "scroll", "field"]);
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
  z.object({ ask: z.literal("toggle"), option: TextOptionSchema }),
]);
export type TextAskDto = z.infer<typeof TextAskSchema>;

/**
 * What is said about a text. Each app has the words in its dictionary, under `textViewer.said` and this name; numbers and
 * sizes are written as the app writes them everywhere.
 */
export const TextSaidKeySchema = z.enum([
  "status",
  "reading",
  "notRead",
  "position",
  "line",
  "changed",
  "readFailed",
  "readTooShort",
  "changesTooFast",
  "binary",
  "windows1252",
  "broken",
  "startedAnew",
  "cannotRead",
  "tooMuchToCopy",
  "copyAgain",
  "optionNotSaved",
  "countingLines",
  "countingLinesAt",
  "linesNotCounted",
  "typeNumber",
  "lines",
  "countFailed",
  "stopped",
  "pressEnter",
  "searching",
  "searchingAt",
  "counting",
  "countingAt",
  "found",
  "foundNotCounted",
  "foundOf",
  "numberOf",
  "notFound",
  "searchFailed",
]);
export type TextSaidKeyDto = z.infer<typeof TextSaidKeySchema>;

/** What goes into a text. */
export const TextValueSchema = z.discriminatedUnion("is", [
  z.object({ is: z.literal("count"), count }),
  z.object({ is: z.literal("size"), bytes: count }),
  /** Written as it is: the name of an encoding, or why something failed. */
  z.object({ is: z.literal("text"), text: z.string() }),
]);
export type TextValueDto = z.infer<typeof TextValueSchema>;

export const TextSaidSchema = z.object({
  key: TextSaidKeySchema,
  values: z.record(z.string(), TextValueSchema),
});
export type TextSaidDto = z.infer<typeof TextSaidSchema>;

/** A button; its words are in the dictionary under `textViewer.tools`. */
export const TextToolViewSchema = z.object({
  tool: TextToolSchema,
  key: z.string().nullable(),
  /** Switched on, or its panel is open. */
  isOn: z.boolean(),
});
export type TextToolViewDto = z.infer<typeof TextToolViewSchema>;

/** Named in the dictionary under `textViewer.panels`. */
export const TextPanelSchema = z.enum(["find", "line"]);
export type TextPanelDto = z.infer<typeof TextPanelSchema>;

export const TextPanelViewSchema = z.object({
  panel: TextPanelSchema,
  /** What its field holds. */
  text: z.string(),
  tools: z.array(TextToolViewSchema),
  outcome: TextSaidSchema.nullable(),
});
export type TextPanelViewDto = z.infer<typeof TextPanelViewSchema>;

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

/** All that is around the lines. */
export const TextFrameSchema = z.object({
  status: TextSaidSchema,
  /** Where the reader is, in up to two parts. */
  place: z.array(TextSaidSchema),
  note: TextNoteViewSchema.nullable(),
  tools: z.array(TextToolViewSchema),
  panel: TextPanelViewSchema.nullable(),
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
