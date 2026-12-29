import type { SCREEN_BAR_PARTS, SCREEN_LINE_PARTS, ScreenTone } from "@fdash-app/contracts";
import {
  DETAILS,
  type Describer,
  describe,
  type Handled,
  inHeader,
  keyed,
  type Part,
  type PartOptions,
  type Parts,
} from "./part.ts";
import { type NeedsValue, needsValue } from "./state.ts";
import { defined, flag } from "./wire.ts";

/**
 * How much room a part of a row or a column takes: `shares` of what the others leave, or a number of `units`. A unit is a line of the
 * app's text with its room, the same in both directions; units go in halves, and from 1 to 200. fdash says how large one is.
 */
type Size =
  | {
      /** 1 beside others without it. In a column it makes the part take the height that is left and scroll by itself. */
      readonly shares?: number | undefined;
      readonly units?: undefined;
    }
  | {
      /** Down it is the least: a part grows with what is in it. */
      readonly units?: number | undefined;
      readonly shares?: undefined;
    };

export type AreaOptions = PartOptions &
  Size & {
    /**
     * The least it can be used with, in units: 12 across and 6 down without. Parts of a row that do not fit beside each other stand
     * below each other, and a border is not moved further (`ui.splitter`).
     */
    readonly atLeast?: number | undefined;
    /** It is left out where the row has not enough room for all. */
    readonly hides?: boolean | undefined;
  };

export type DetailsOptions = AreaOptions & {
  /**
   * What the details are about: the `rowKey` of the row, or of all rows they are for together. With another one the parts are
   * new ones, so nothing typed for one record can get into another. Nothing that is edited there belongs into it, such as a name.
   */
  readonly of: string | number | readonly (string | number)[];
  /** Small buttons at the title, such as "Previous" and "Next"; one with an `icon` is that alone. They keep the focus when the details become others. */
  readonly actions?: Parts<Part<"button">> | undefined;
  /**
   * Where there is no room beside the others, the details cover the screen. `false` leaves them out there, so a screen that shows
   * the details of the row under the cursor sets it to `true` only when the user opens a row.
   */
  readonly open?: boolean | undefined;
};

/** What may stand in a row: all that may stand in a column, and each gets its share of the width. Controls beside each other are a `ui.bar`. */
export type RowPart = Part;

/** What may stand in a line. A field with its frame is higher than one, so fields go into a `ui.bar`. */
export type LinePart = Part<(typeof SCREEN_LINE_PARTS)[number]>;

/** What may stand in a bar. */
export type BarPart = Part<(typeof SCREEN_BAR_PARTS)[number]>;

/** Units go in halves, as half of one is a whole number of pixels. */
function halves(name: string, value: number | undefined, id: string, to: Describer): number | undefined {
  if (value === undefined) return undefined;
  if (!(value >= 1 && value <= 200))
    throw new Error(`\`${name}\` is ${value}, and it has to be from 1 to 200`);
  const rounded = Math.round(value * 2) / 2;
  if (rounded !== value)
    to.advise(`${id} ${name}`, `\`${name}\` is ${value}, and units go in halves, so it counts as ${rounded}`);
  return rounded;
}

function sizeOf(options: AreaOptions, id: string, to: Describer) {
  const { shares, hides } = options;
  const units = halves("units", options.units, id, to);
  const atLeast = halves("atLeast", options.atLeast, id, to);
  if (shares !== undefined && !(shares >= 0.01 && shares <= 1000))
    throw new Error(`\`shares\` is ${shares}, and it has to be from 0.01 to 1000`);
  return defined({ shares, units, atLeast, littleRoom: hides === true ? ("hide" as const) : undefined });
}

const area =
  <Type extends "row" | "column", P extends Part>(type: Type) =>
  (parts: Parts<P>, options: AreaOptions = {}): Part<Type> => ({
    type,
    ...keyed(options),
    [describe]: (id, to) =>
      to.add({ type, id, ...sizeOf(options, id, to), children: to.children(id, parts) }),
  });

/** Parts beside each other. Where they lack room fdash puts them below each other, leaves out those with `hides`, and lays details over. */
export const row = area<"row", RowPart>("row");

/** Parts below each other. Bars, lines and panels at its two ends stay in sight, and what is between them scrolls. */
export const column = area<"column", Part>("column");

export interface LineOptions extends PartOptions {
  /** What the whole line means: its sign stands at the beginning, and the texts without a tone of their own take it. */
  readonly tone?: ScreenTone | undefined;
}

/** One low line of small things, such as a status: 1 unit high. */
export const line = (parts: Parts<LinePart>, options: LineOptions = {}): Part<"line"> => ({
  type: "line",
  ...keyed(options),
  [describe]: (id, to) =>
    to.add({ type: "line", id, children: to.children(id, parts), ...defined({ tone: options.tone }) }),
});

export interface BarOptions extends LineOptions {
  /** What it is called for those who do not see it, such as "Tools for the shelves"; worth it where a screen has several. */
  readonly label?: string | undefined;
}

/**
 * One line of things beside each other, 1.5 units high. It only arranges them: a `ui.spacer` puts what follows at the other end. Where there
 * is not enough room texts are cut first, then a `ui.menu` in it hides what it may, then fields get narrower. Buttons beside a menu are
 * always seen, so more than one or two belong into it.
 */
export const bar = (parts: Parts<BarPart>, options: BarOptions = {}): Part<"bar"> => ({
  type: "bar",
  ...keyed(options),
  [describe]: (id, to) =>
    to.add({
      type: "bar",
      id,
      children: to.children(id, parts),
      ...defined({ label: options.label, tone: options.tone }),
    }),
});

/**
 * The header of the tab, up to the buttons that fdash has at its end. It takes and does what a `ui.bar` does:
 * `ui.header([ui.title(file.displayName), ui.spacer(), tools])`. Once, and in the screen itself, wherever in the list. Without it there is
 * no header, and its room goes to the screen; only a window of its own then has the name of the file or the page there.
 */
export const header = (parts: Parts<BarPart>, options: BarOptions = {}): Part<"bar"> => ({
  ...bar(parts, options),
  [inHeader]: true,
});

/** Takes the room that is left, so that what follows it goes to the other end: across in a row, a bar and a line, down in a column. */
export const spacer = (): Part<"spacer"> => ({
  type: "spacer",
  [describe]: (id, to) => to.add({ type: "spacer", id }),
});

export interface SplitterOptions extends PartOptions {
  /** What it is called for those who do not see it, such as "Width of the shelves"; worth it where a screen has several. */
  readonly label?: string | undefined;
}

/**
 * Lets the user move the border between the part before it and the part after it, in a row or a column; other borders are fixed. The
 * sizes the two parts have in the view are where it begins, and `atLeast` is how small they get. fdash keeps its place as long as the
 * tab is open.
 *
 * With `bind`, or `value` and `onChange`, the plugin keeps the place instead: what the part before the border has of the two beside it, in
 * percent, 1 to 99. It counts in place of the sizes of the two parts, and changes once, when the user lets go. Then fdash can remember
 * it, and the plugin can offer some of its own. A double click puts a bound one back to what its state began with.
 */
export const splitter = (
  options: SplitterOptions = {},
): Part<"splitter"> & NeedsValue<Part<"splitter">, number> => ({
  ...border(options),
  ...needsValue<Part<"splitter">, number>(
    (value, onChange, beginning) => border(options, value, onChange, beginning),
    isShare,
  ),
});

const isShare = (value: unknown): value is number => typeof value === "number" && value >= 1 && value <= 99;

const border = (
  { label, ...options }: SplitterOptions,
  value?: number,
  onChange?: (value: number) => Handled,
  beginning?: unknown,
): Part<"splitter"> => ({
  type: "splitter",
  ...keyed(options),
  [describe]: (id, to) => {
    if (value !== undefined && !isShare(value))
      throw new Error(`The value of a splitter is a percentage from 1 to 99, not ${value}`);
    to.add({
      type: "splitter",
      id,
      ...defined({ label, value, beginning: isShare(beginning) ? beginning : undefined }),
    });
    if (onChange !== undefined)
      to.listen(id, "change", ({ value: place }) =>
        typeof place === "number" ? onChange(place) : undefined,
      );
  },
});

/** Controls for one thing that the user opened, such as a search, with a button that closes them. It stays as long as the view has it. */
export const panel = (
  label: string,
  parts: Parts,
  onClose: () => Handled,
  options: PartOptions = {},
): Part<"panel"> => ({
  type: "panel",
  ...keyed(options),
  [describe]: (id, to) => {
    const busy = to.isClosing(id) ? { busy: true as const } : {};
    to.add({ type: "panel", id, label, children: to.children(id, parts), ...busy });
    to.listen(id, "dismiss", onClose);
  },
});

/** What was chosen in the other parts of a `ui.row`. Without room beside them it covers the screen, with a way back (`onClose`). */
export const details = (
  title: string,
  parts: Parts,
  onClose: () => Handled,
  options: DetailsOptions,
): Part<"details"> => ({
  type: "details",
  ...keyed(options),
  [describe]: (id, to) => {
    const { of, actions, open = true } = options;
    const record = to.nameOf(of);
    const children = to.children(`${id}${DETAILS}${record}`, parts);
    const more = {
      actions: actions && to.children(`${id}.actions`, actions, record),
      open: flag(open),
    };
    to.add({ type: "details", id, record, title, children, ...sizeOf(options, id, to), ...defined(more) });
    to.listen(id, "dismiss", onClose);
  },
});

/**
 * Two arrangements of one place: `narrow` where that place has little room (under 24 units: about 530 px with a mouse, 720 with a
 * finger), else `wide`. fdash picks one by the room there is, not by the device, and the plugin does not hear which. A part with the
 * same `key` in both is the same one, and so is one that was made once and put into both.
 */
export const byRoom = <Wide extends Part, Narrow extends Part>({
  wide,
  narrow,
}: {
  readonly wide: Parts<Wide>;
  readonly narrow: Parts<Narrow>;
}): Part<(Wide | Narrow)["type"]> => {
  const either: Part = {
    type: "byRoom",
    [describe]: (id, to) => to.add({ type: "byRoom", id, ...to.arrangements(id, wide, narrow) }),
  };
  // It may stand wherever the parts in it may.
  return either;
};
