import type { ScreenElementOf, ScreenPicture, ScreenPictureShape, ScreenTone } from "@fdash-app/contracts";
import { bar, byRoom, column, details, header, line, panel, row, spacer, splitter } from "./areas.ts";
import { button } from "./button.ts";
import { checkbox, numberField, select, textField } from "./fields.ts";
import { filter } from "./filter.ts";
import { ScreenChangedError } from "./handler-runs.ts";
import { menu, separator } from "./menu.ts";
import {
  describe,
  type Handled,
  isPlaced,
  keyed,
  keyOf,
  type Nothing,
  ownKey,
  type Part,
  type PartOptions,
  type Parts,
  type ShortcutOptions,
} from "./part.ts";
import type { ScreenTask } from "./screen-tasks.ts";
import type { ShowOptions } from "./show.ts";
import { table } from "./table.ts";
import { textEditPart } from "./text-edit-part.ts";
import { textPlacePart, textViewPart } from "./text-view-part.ts";
import { defined, flag } from "./wire.ts";

/** What a part means; fdash gives each tone its look and a sign that is read out. `quiet`, without a sign: it needs nobody. */
interface Toned {
  readonly tone?: ScreenTone | undefined;
}

export interface TextOptions extends PartOptions, Toned {
  /** It counts more than what is around it. */
  readonly strong?: boolean | undefined;
  /** A screen reader says it when it changes. */
  readonly announce?: boolean | undefined;
  /** @deprecated since 0.7.1: `tone: "quiet"`, `strong: true` and `announce: true` (`status`), which go together. */
  readonly style?: "quiet" | "strong" | "status" | undefined;
}

export interface BannerOptions extends PartOptions {
  /** `info` without it. */
  readonly tone?: ScreenTone | undefined;
  readonly actions?: Parts<Part<"button">> | undefined;
}

/** The `tone` is that of the title. */
export interface SectionOptions extends PartOptions, Toned {
  /** Buttons at the title; one with an `icon` is that alone. */
  readonly actions?: Parts<Part<"button">> | undefined;
  /** The user can fold it; `true` begins folded, `"auto"` only where there is little room. */
  readonly collapsed?: boolean | "auto" | undefined;
}

export interface Card {
  /** Says which one it is, as `rowKey` does for a row. */
  readonly key: string | number;
  readonly title: string;
  readonly subtitle?: string | undefined;
  readonly text?: string | undefined;
  readonly picture?: ScreenPicture | undefined;
  readonly selected?: boolean | undefined;
  /** Short ones, beside each other: "112 min". */
  readonly facts?: readonly string[] | undefined;
  /** A mark: "In the file". */
  readonly badge?: string | undefined;
  readonly badgeTone?: ScreenTone | undefined;
  readonly onOpen: () => Handled;
}

/** The `tone` is that of the value. */
export interface Fact extends Toned {
  readonly name: string;
  readonly value: string;
  /** The value before, where it shows a change. */
  readonly was?: string | undefined;
  /** A remark on the value, such as where it is from. */
  readonly info?: string | undefined;
}

export interface Snippet {
  /** What is written. */
  readonly text: string;
  /** What stands on the button instead of the text. */
  readonly label?: string | undefined;
  readonly info?: string | undefined;
}

type Disabled = PartOptions & { readonly disabled?: boolean | undefined };

/**
 * The elements of a screen. The order of what they take is always the same: the label or text, the content or choices, the handler,
 * options. An element with a value gets it afterwards: `ui.checkbox("Wrap").bind(state)`, or `.value(...).onChange(...)`.
 */
export const ui = {
  text: (text: string, options: TextOptions = {}): Part<"text"> =>
    plain("text", options, {
      text,
      ...defined({
        tone: options.tone ?? (options.style === "quiet" ? options.style : undefined),
        strong: flag(options.strong ?? options.style === "strong"),
        announce: flag(options.announce ?? options.style === "status"),
      }),
    }),

  /** A text that is the heading of what follows, such as the name in `ui.header`. Where there is no room it is cut, and whole as a tooltip. */
  title: (text: string, options: PartOptions & Toned = {}): Part<"text"> =>
    plain("text", options, { text, style: "title", ...defined({ tone: options.tone }) }),

  /** Something the user should not miss. */
  banner: (text: string, options: BannerOptions = {}): Part<"banner"> => ({
    type: "banner",
    ...keyed(options),
    [describe]: (id, to) => {
      const children = options.actions && to.children(id, options.actions);
      to.add({ type: "banner", id, tone: options.tone ?? "info", text, ...defined({ children }) });
    },
  }),

  button,
  menu,
  separator,

  /** A page of the web (`https:`), opened outside of fdash. */
  link: (
    label: string,
    url: string,
    options: PartOptions & ShowOptions & ShortcutOptions = {},
  ): Part<"link"> =>
    plain("link", options, {
      label,
      url,
      ...defined({ show: options.show, shortcut: options.shortcut }),
    }),

  row,
  column,
  line,
  bar,
  header,
  spacer,
  splitter,
  panel,
  details,
  byRoom,

  textField,
  numberField,
  checkbox,
  select,
  filter,

  /** Parts that belong together, below a title. */
  section: (title: string, parts: Parts, options: SectionOptions = {}): Part<"section"> => ({
    type: "section",
    ...keyed(options),
    [describe]: (id, to) => {
      const { actions, collapsed, tone } = options;
      const folds = { true: "yes", false: "no", auto: "auto", undefined: undefined } as const;
      const children = to.children(id, parts);
      const own = {
        actions: actions && to.children(`${id}.actions`, actions),
        collapsed: folds[`${collapsed}`],
        tone,
      };
      to.add({ type: "section", id, title, children, ...defined(own) });
    },
  }),

  /** Stands in front of the screen as long as the view has it, so `onClose` has to take it away. */
  dialog: (
    title: string,
    parts: Parts,
    onClose: () => Handled,
    options: PartOptions = {},
  ): Part<"dialog"> => ({
    type: "dialog",
    ...keyed(options),
    [describe]: (id, to) => {
      const busy = to.isClosing(id) ? { busy: true as const } : {};
      to.add({ type: "dialog", id, title, children: to.children(id, parts), ...busy });
      to.listen(id, "dismiss", onClose);
    },
  }),

  /** How far a task is, with Cancel. It shows nothing once the task ended well, and the reason when it failed. */
  progress: (task: ScreenTask, options: PartOptions = {}): Part<"progress"> => ({
    type: "progress",
    ...keyed(options),
    [describe]: (id, to) => {
      const { title, status, isRunning, progress, error } = task;
      if (isRunning) {
        const far = defined({ done: progress.itemsDone, total: progress.itemsTotal });
        to.add({ type: "progress", id, label: title, ...far, cancellable: true });
        to.listen(id, "press", () => task.cancel());
      } else if (error === undefined) to.add({ type: "text", id, text: "" });
      else {
        const tone = status === "cancelled" ? "info" : status === "unknown" ? "warning" : "error";
        to.add({ type: "banner", id, tone, text: `${title}: ${error}` });
      }
    },
  }),

  table,
  textView: textViewPart,
  textEdit: textEditPart,
  textPlace: textPlacePart,

  /**
   * The parts of one step of a flow. Another `name` makes all of them new ones, although they stand at the same places:
   * a double-click on "Next" does not press the "Next" of the step after, and no text or error stays behind.
   */
  step: (name: string, parts: Parts): readonly (Part | Nothing)[] =>
    parts.flatMap((part, index) =>
      (isList(part) ? part : [part]).map((one, at) => {
        if (!one) return one;
        const named = one.key === undefined || one[isPlaced] ? undefined : `:${one.key}`;
        const place = isList(part) ? `${index}.${named ?? at}` : (named ?? index);
        return {
          ...one,
          key: `${name}/${place}`,
          ...(named === undefined || one.key === undefined
            ? { [isPlaced]: true as const }
            : { [ownKey]: one[ownKey] ?? one.key }),
        };
      }),
    ),

  /** Things to choose one of, each with more to say than a label. */
  cards: (
    label: string,
    cards: readonly Card[],
    options: Disabled & { readonly pictures?: ScreenPictureShape | undefined } = {},
  ): Part<"cards"> => ({
    type: "cards",
    ...keyed(options),
    [describe]: (id, to) => {
      const items = cards.map(
        ({ key, title, subtitle, text, picture, selected, facts, badge, badgeTone }) => ({
          key: keyOf(key),
          title,
          ...defined({ subtitle, text, picture, selected: flag(selected), facts: facts?.slice() }),
          ...defined({ badge, badgeTone }),
        }),
      );
      to.add({
        type: "cards",
        id,
        label,
        items,
        ...defined({ disabled: flag(options.disabled), pictures: options.pictures }),
      });
      to.listen(id, "open", ({ row }) => {
        const card = cards.find(({ key }) => keyOf(key) === row);
        if (card === undefined) throw new ScreenChangedError();
        return card.onOpen();
      });
    },
  }),

  /** Names with their values, to read. */
  facts: (facts: readonly Fact[], options: PartOptions = {}): Part<"facts"> =>
    plain("facts", options, {
      items: facts.map(({ name, value, info, was, tone }) => ({
        name,
        value,
        ...defined({ info, was, tone }),
      })),
    }),

  /** `alt` says what it shows to who does not see it; empty when a text beside it says so. */
  image: (
    picture: ScreenPicture,
    alt: string,
    options: PartOptions & {
      /** `line`: as high as a line of text, for a logo beside words; the only one in a `ui.line` or a `ui.bar`. */
      readonly size?: "line" | "small" | "large" | undefined;
      readonly shape?: ScreenPictureShape | undefined;
    } = {},
  ): Part<"image"> =>
    plain("image", options, { picture, alt, ...defined({ size: options.size, shape: options.shape }) }),

  /** Texts to pick, written at the cursor of the field with `snippets` that had the focus last. */
  snippets: (label: string, snippets: readonly Snippet[], options: Disabled = {}): Part<"snippets"> =>
    plain("snippets", options, {
      label,
      items: snippets.map(({ text, label, info }) => ({ text, ...defined({ label, info }) })),
      ...defined({ disabled: flag(options.disabled) }),
    }),

  /** A picture from the plugin's folder `assets/`. */
  asset: (path: string, { dark }: { readonly dark?: string | undefined } = {}): ScreenPicture => ({
    from: "asset",
    path,
    ...defined({ dark }),
  }),
  /** A picture that a task stored for the user under `key`, as a `data:` URL of pixels (PNG, JPEG, WebP, ...), never SVG. */
  stored: (key: string): ScreenPicture => ({ from: "kv", key }),
} as const;

const isList = (part: Part | Nothing | readonly (Part | Nothing)[]): part is readonly (Part | Nothing)[] =>
  Array.isArray(part);

type Silent = "text" | "facts" | "image" | "link" | "snippets";

/** A part that says something and hears nothing. */
function plain<T extends Silent>(
  type: T,
  options: PartOptions,
  element: Omit<ScreenElementOf<T>, "id" | "type">,
): Part<T> {
  const described = (id: string) => ({ type, id, ...element }) as unknown as ScreenElementOf<T>;
  return { type, ...keyed(options), [describe]: (id, to) => to.add(described(id)) };
}
