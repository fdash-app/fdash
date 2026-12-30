import { z } from "zod";
import { ErrorBodySchema, IdSchema, VfsPathSchema } from "../common.ts";
import { EntrySchema } from "../entries.ts";
import { PluginErrorSchema } from "../generated/plugin-runtime-schemas.ts";
import { FrameJobSchema } from "../plugins/frame-protocol.ts";
import { SHORTCUT_NAME_PATTERN } from "../plugins/shortcuts.ts";
import { ScreenElementIdSchema } from "./screen-elements.ts";
import { SCREEN_LIMITS } from "./screen-limits.ts";
import { ScreenTextNewsSchema } from "./screen-text.ts";
import { ScreenTextEditNewsSchema } from "./screen-text-edit.ts";

const Key = z.string().max(SCREEN_LIMITS.key);
const n = z.int().positive();
/** What the user does names the element, and the version of the last update they saw. */
const at = { n, id: ScreenElementIdSchema, seen: z.int().nonnegative() };

/**
 * The keyboard says it again, as the key is held down; sent only for what `repeats`, once everything before it is answered. The plugin
 * leaves it out while its handler still works.
 */
const held = z.literal(true).optional();

/** A file or folder handed to a screen; `path` as the core writes it. */
export const ScreenFileSchema = z.object({
  path: VfsPathSchema,
  displayName: z.string().min(1),
  kind: EntrySchema.shape.kind,
});

/** The file that a viewer's screen shows. The user interface names its path, and the core says how it is. */
export const ScreenViewedFileSchema = z.object({
  path: VfsPathSchema,
  /** Absent when an archive does not tell it. */
  size: z.int().nonnegative().optional(),
  /** Milliseconds since 1970. */
  modifiedAt: z.number().optional(),
  /** Why it cannot be read, such as `notFound`, as the core says; the screen is there all the same, so that the user can go on. */
  problem: PluginErrorSchema.optional(),
});

/** A file that a viewer's screen can show instead of the one it shows. */
export const ScreenNeighbourSchema = z.object({ path: VfsPathSchema, displayName: z.string().min(1) });

const NeighboursSchema = z.array(ScreenNeighbourSchema).max(SCREEN_LIMITS.neighbours);

/**
 * The files around the one that a viewer's screen shows, in the list the user sees: the nearest first. Without `index` fdash
 * does not know the list.
 */
export const ScreenAroundSchema = z.object({
  before: NeighboursSchema,
  after: NeighboursSchema,
  first: ScreenNeighbourSchema.optional(),
  last: ScreenNeighbourSchema.optional(),
  index: z.int().nonnegative().optional(),
  count: z.int().nonnegative().optional(),
});

/** What a screen is opened with. */
export const ScreenOpeningSchema = z.object({
  /** Of a viewer's screen alone, and there always. */
  file: ScreenViewedFileSchema.optional(),
  /** Of a viewer's screen, when fdash has the list the user came from; later ones are told by the message `around`. */
  around: ScreenAroundSchema.optional(),
  /** What was marked, else the item under the cursor; absent when fdash does not have them any more. */
  files: z.array(ScreenFileSchema).optional(),
  /** What the screen saved with `saveState` before it was opened again. */
  state: z.unknown().optional(),
  /**
   * What the screen remembers for the user on this kind of device, by the names of its values (`remember`). Only the core knows it:
   * what a client sends here is dropped. Absent when there is nothing.
   */
  remembered: z.record(z.string(), z.unknown()).optional(),
  /** The language of fdash, such as `en`. */
  locale: z.string().min(2),
});

/**
 * What happened (user interface to plugin), numbered by `n` from 1 on without a gap. An update says with `answers` up to
 * which one it knows. Elements are named by id, rows, columns and their buttons by key. What the user did to an element
 * that is another one since the update they saw does not count (`seen`).
 */
export const ScreenMessageSchema = z.discriminatedUnion("type", [
  /**
   * The new value of a field. While one waits for its answer the next is held back, and only the newest is sent. A number: the
   * new place of a splitter with a `value`.
   */
  z.object({
    type: z.literal("change"),
    ...at,
    value: z.union([z.string().max(SCREEN_LIMITS.text), z.boolean(), z.number().min(1).max(99)]),
  }),
  /** Enter in a field with `submits`. */
  z.object({ type: z.literal("submit"), ...at, held }),
  /** A button; with `row` the action of a row. For a progress: cancel. */
  z.object({
    type: z.literal("press"),
    ...at,
    row: Key.optional(),
    action: Key.optional(),
    held,
  }),
  /** The keys of a shortcut that the screen wants to hear of (`shortcuts` of the element `screen`, which `id` names). */
  z.object({ type: z.literal("shortcut"), ...at, name: z.string().regex(SHORTCUT_NAME_PATTERN), held }),
  /** The user closed a dialog. */
  z.object({ type: z.literal("dismiss"), ...at }),
  /** The rows of a table that the user interface wants to have, now and after every change. */
  z.object({
    type: z.literal("rows"),
    n,
    id: ScreenElementIdSchema,
    from: z.int().nonnegative(),
    count: z.int().nonnegative().max(SCREEN_LIMITS.rowsAtOnce),
  }),
  /**
   * `to`: all rows from `row` to that one. Without `row`: all there are. A heading stands for the rows of its group. `only`: the
   * others are not selected any more.
   */
  z.object({
    type: z.literal("select"),
    ...at,
    row: Key.optional(),
    to: Key.optional(),
    selected: z.boolean(),
    only: z.literal(true).optional(),
  }),
  z.object({ type: z.literal("collapse"), ...at, row: Key, collapsed: z.boolean() }),
  /** A row (`opens`) or a card. */
  z.object({ type: z.literal("open"), ...at, row: Key }),
  z.object({ type: z.literal("cursor"), ...at, row: Key }),
  z.object({ type: z.literal("sort"), ...at, column: Key, descending: z.boolean() }),
  z.object({
    type: z.literal("edit"),
    ...at,
    row: Key,
    column: Key,
    value: z.string().max(SCREEN_LIMITS.label),
  }),
  /**
   * Values for many cells at once, such as pasted ones: `lines` for `row` and the rows after it, headings passed over; or the one
   * line for every selected row. Cells that cannot be edited are passed over.
   */
  z.object({
    type: z.literal("paste"),
    ...at,
    row: Key,
    columns: z.array(Key).min(1).max(SCREEN_LIMITS.columns),
    lines: z
      .array(z.array(z.string().max(SCREEN_LIMITS.label)).max(SCREEN_LIMITS.columns))
      .min(1)
      .max(SCREEN_LIMITS.pastedRows),
    everySelected: z.literal(true).optional(),
  }),
  /**
   * How a view of a text is now, whenever that changed; while one waits for its answer the next is held back. `news` is absent until
   * something of the text is seen. `problem`: why nothing more of it is read or it was not saved, in the words that the user sees.
   */
  z.object({
    type: z.literal("textView"),
    n,
    view: z.int().positive(),
    news: ScreenTextNewsSchema.optional(),
    /** Of a `textEdit` alone, once its text is there. */
    edit: ScreenTextEditNewsSchema.optional(),
    problem: z.string().optional(),
  }),
  /** The answer to a call of the plugin: a result, or an error. */
  z.object({
    type: z.literal("answer"),
    n,
    call: z.int().nonnegative(),
    result: z.unknown().optional(),
    error: ErrorBodySchema.optional(),
  }),
  /** A job of the plugin is new to the screen or changed. */
  z.object({ type: z.literal("job"), n, job: FrameJobSchema }),
  /**
   * What became of the plan a task of the screen proposed. `waiting`: its preview does not show, it waits at its job.
   * `closed`: the user put the preview away. `started`: they agreed, or it needed no preview, and a
   * job of its own runs it.
   */
  z.object({
    type: z.literal("plan"),
    n,
    planId: IdSchema,
    state: z.enum(["shown", "waiting", "closed", "started"]),
  }),
  /** The settings of the plugin changed; the plugin reads them itself. */
  z.object({ type: z.literal("settings"), n }),
  z.object({ type: z.literal("files"), n, files: z.array(ScreenFileSchema).min(1) }),
  z.object({ type: z.literal("locale"), n, locale: z.string().min(2) }),
  /**
   * The files around `path`, the one that a viewer's screen shows. Sent after the call `around` and after every change.
   */
  z.object({
    type: z.literal("around"),
    n,
    path: VfsPathSchema,
    ...ScreenAroundSchema.shape,
  }),
  /** An update was lost: describe the whole screen again. */
  z.object({ type: z.literal("repeat"), n }),
]);

export type ScreenFile = z.infer<typeof ScreenFileSchema>;
export type ScreenNeighbour = z.infer<typeof ScreenNeighbourSchema>;
export type ScreenAround = z.infer<typeof ScreenAroundSchema>;
export type ScreenOpening = z.infer<typeof ScreenOpeningSchema>;
export type ScreenMessage = z.infer<typeof ScreenMessageSchema>;
/** What the user did to an element. */
export type ScreenUserMessage = Extract<ScreenMessage, { seen: number }>;
export type ScreenMessageType = ScreenMessage["type"];
