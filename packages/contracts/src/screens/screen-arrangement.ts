import { z } from "zod";
import { ScreenElementIdSchema } from "./screen-element-id.ts";
import { SCREEN_LIMITS } from "./screen-limits.ts";
import { ScreenToneSchema } from "./screen-tone.ts";

/**
 * The elements that say how a screen is divided (ADR-0060). Sizes are units: a line of the app's text with its room, the same in both
 * directions. No element says how wide the screen is, as only fdash knows that.
 */
const Ids = z.array(ScreenElementIdSchema).max(SCREEN_LIMITS.items);
const Title = z.string().max(SCREEN_LIMITS.label);
/** Whole ones and halves (an SDK refuses others); 1 is the least. */
const Units = z.number().min(1).max(200);

/**
 * Whether it is seen in a `menu`: `always`, or `never` but behind the three dots. Without it, while there is room; the last ones go behind
 * the dots first. Elsewhere it means nothing.
 */
export const Show = z.enum(["always", "never"]).optional();

/** Of the whole line: its sign stands at the beginning, and the texts in it that have no tone of their own take it. */
const Tone = ScreenToneSchema.optional();

/** How much room a part takes of what it stands in, along the direction of that. */
const placed = {
  /** Its part of the room that is left; 1 beside others without it. */
  shares: z.number().min(0.01).max(1000).optional(),
  /** This much instead of a share. Down it is the least: a part grows with what is in it. */
  units: Units.optional(),
  /**
   * The least it can be used with: 12 across and 6 down without. Where the parts of a row have less, they do not stand beside each
   * other; down it only says how far the user can move a border.
   */
  atLeast: Units.optional(),
  /** `hide`: it is left out where the row has not enough room for all. */
  littleRoom: z.enum(["hide"]).optional(),
};

export const arrangementElements = [
  /** Parts beside each other; below each other where they lack room. */
  z.object({ type: z.literal("row"), id: ScreenElementIdSchema, children: Ids, ...placed }),
  /** Parts below each other. Bars, lines and panels at its two ends stay in sight, what is between them scrolls. */
  z.object({ type: z.literal("column"), id: ScreenElementIdSchema, children: Ids, ...placed }),
  /** One line of small things, 1 unit high: texts, small buttons, progress. */
  z.object({ type: z.literal("line"), id: ScreenElementIdSchema, children: Ids, tone: Tone }),
  /**
   * One line of things beside each other, as a part of the screen or as the header of its tab. It only arranges them: where they lack room
   * texts are cut, then a `menu` in it hides what it may, then fields get narrower. `label`: its name for those who do not see it.
   */
  z.object({
    type: z.literal("bar"),
    id: ScreenElementIdSchema,
    label: Title.optional(),
    children: Ids,
    tone: Tone,
  }),
  /**
   * Actions in one line, wherever they stand. Those with an `icon` show as that alone. Which ones are seen says their `show` and the room it
   * is given; the others stand behind three dots at its end, as a menu: a check box with a tick, a select or a filter as an entry that opens
   * its options. Its children are buttons, check boxes, selects, filters, links and separators.
   */
  z.object({
    type: z.literal("menu"),
    id: ScreenElementIdSchema,
    label: Title.optional(),
    children: Ids,
  }),
  /** A line between two groups of a `menu`, behind its dots. */
  z.object({ type: z.literal("separator"), id: ScreenElementIdSchema }),
  /** Controls for one thing that the user opened and closes again (`dismiss`), such as a search. */
  z.object({
    type: z.literal("panel"),
    id: ScreenElementIdSchema,
    label: Title,
    children: Ids,
    /** As for a dialog: closed, and the plugin still works on that. */
    busy: z.literal(true).optional(),
  }),
  /**
   * What was chosen in the parts it stands beside in a row. Where the row has not enough room it lies over the whole screen while it is
   * `open`, with a way back (`dismiss`), and is left out otherwise.
   */
  z.object({
    type: z.literal("details"),
    id: ScreenElementIdSchema,
    /** Names the record or records they are of. */
    record: ScreenElementIdSchema,
    title: Title,
    children: Ids,
    /** Buttons at the title. */
    actions: Ids.optional(),
    open: z.literal(true).optional(),
    ...placed,
  }),
  /** Nothing to see: it takes the room that is left, so what follows goes to the other end. Several share it. */
  z.object({ type: z.literal("spacer"), id: ScreenElementIdSchema }),
  /**
   * A border that the user may move, between the two parts it stands between in a row or a column; every other border is fixed. It is
   * not there where these parts are not beside each other. fdash keeps its place, unless the plugin does and says it as `value`: then
   * it hears of a new one (`change`) once at the end, and what it describes next holds.
   */
  z.object({
    type: z.literal("splitter"),
    id: ScreenElementIdSchema,
    /** What it is called for those who do not see it. */
    label: Title.optional(),
    /** What the part before it has of the two beside it, in percent; it counts in place of their own sizes. */
    value: z.number().min(1).max(99).optional(),
    /** Where a double click puts one with a `value`, as a `change` like any other; without it that does nothing. */
    beginning: z.number().min(1).max(99).optional(),
  }),
  /**
   * Two arrangements of one place. fdash draws `narrow` where that place has little room, else `wide`. An element may stand in both,
   * and stays the same one.
   */
  z.object({ type: z.literal("byRoom"), id: ScreenElementIdSchema, wide: Ids, narrow: Ids }),
] as const;
