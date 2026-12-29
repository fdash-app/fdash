import type { ScreenIcon } from "@fdash-app/contracts";
import { type NumberRange, toNumber } from "./numbers.ts";
import {
  type Describer,
  describe,
  type Handled,
  keyed,
  type Part,
  type PartOptions,
  type ShortcutOptions,
} from "./part.ts";
import type { ShowOptions } from "./show.ts";
import { type NeedsValue, needsValue } from "./state.ts";
import { keyActOf } from "./text-view.ts";
import { defined, flag } from "./wire.ts";

export interface FieldOptions extends PartOptions {
  /** A line below the field. */
  readonly info?: string | undefined;
  /** What is wrong with the value; it takes the place of `info`. */
  readonly error?: string | undefined;
  readonly disabled?: boolean | undefined;
}

/** Of a field that a `ui.menu` may hold. */
export type ChoiceOptions = FieldOptions & ShowOptions;

export interface TextFieldOptions extends FieldOptions, ShortcutOptions {
  readonly placeholder?: string | undefined;
  /** The field stands for several things with different values. Give it `value("")`; the handler runs only when something was typed. */
  readonly mixed?: boolean | undefined;
  /** Values the user may take, such as those that are there already; any other one counts too. */
  readonly suggestions?: readonly string[] | undefined;
  /** It takes several lines and grows with them. */
  readonly multiline?: boolean | undefined;
  /** `code` for templates and patterns, `search` for a filter. */
  readonly kind?: "code" | "search" | undefined;
  readonly maxLength?: number | undefined;
  /** `ui.snippets` write into it, between these texts: `{ before: "{{ ", after: " }}" }`. */
  readonly snippets?: { readonly before: string; readonly after: string } | undefined;
  /**
   * Enter, with Ctrl where the text has several lines; fdash itself does `view.findNext` and the like. Without it Enter presses the primary button of the same part. An Enter with a
   * modifier that a shortcut of the screen has, such as Shift+Enter, is the shortcut's.
   */
  readonly onSubmit?: (() => Handled) | undefined;
  /** Only beside `onSubmit`: {@link RepeatedFieldOptions}. */
  readonly repeats?: false | undefined;
}

/** Of a text field that a held Enter submits again and again. */
export interface RepeatedFieldOptions extends Omit<TextFieldOptions, "onSubmit" | "repeats"> {
  readonly onSubmit: () => Handled;
  /**
   * While the user holds Enter down `onSubmit` runs again and again, each time once it is done: for steps, such as
   * from match to match. Without it a held Enter counts once.
   */
  readonly repeats: boolean | undefined;
}

/** What a handler threw stands at its field, unless the author says there what is wrong. */
function common(
  id: string,
  to: Describer,
  label: string,
  value: string,
  { info, error, disabled }: FieldOptions,
) {
  const refusal = to.refusal(label, value, id);
  return { info, error: error ?? refusal, refused: flag(refusal !== undefined), disabled: flag(disabled) };
}

export const textField = (
  label: string,
  options: TextFieldOptions | RepeatedFieldOptions = {},
): NeedsValue<Part<"textField">, string> =>
  needsValue(
    (value, onChange) => ({
      type: "textField",
      ...keyed(options),
      [describe]: (id, to) => {
        const { placeholder, mixed, suggestions, multiline, kind, maxLength, snippets } = options;
        const { onSubmit, repeats, shortcut } = options;
        // JavaScript has no types to refuse it.
        if (repeats === true && onSubmit === undefined)
          throw new Error(`The field '${label}' has \`repeats\`, but no \`onSubmit\` to run again`);
        const enter = keyActOf(onSubmit);
        const own = defined({
          ...common(id, to, label, value, options),
          placeholder,
          mixed: flag(mixed),
          suggestions: suggestions && [...suggestions],
          multiline: flag(multiline),
          kind,
          maxLength,
          submits: flag(onSubmit !== undefined && enter === undefined),
          act: enter && { view: to.numberOf(enter.view), do: enter.do },
          repeats: flag(repeats),
          shortcut,
          snippets,
        });
        to.add({ type: "textField", id, label, value, ...own });
        to.listen(id, "change", ({ value: typed }) => onChange(String(typed)));
        if (onSubmit !== undefined && enter === undefined) to.listen(id, "submit", onSubmit);
      },
    }),
    (value) => typeof value === "string",
  );

type NumberFieldOptions = FieldOptions & NumberRange & Pick<TextFieldOptions, "mixed" | "shortcut">;

/**
 * Its value is a number, and `undefined` when the field was emptied; with `required: true` that is refused. What is no number, or out
 * of `min` and `max`, is refused at the field too.
 */
export function numberField<Required extends boolean = false>(
  label: string,
  options: NumberFieldOptions & { readonly required?: Required } = {},
): NeedsValue<Part<"textField">, Required extends true ? number : number | undefined, number | undefined> {
  return needsValue(
    (value, onChange) => ({
      type: "textField",
      ...keyed(options),
      [describe]: (id, to) => {
        const { min, max, required, mixed, shortcut } = options;
        const text = String(value ?? "");
        const own = defined({
          ...common(id, to, label, text, options),
          min,
          max,
          required: flag(required),
          mixed: flag(mixed),
          shortcut,
        });
        to.add({ type: "textField", id, label, value: text, kind: "number", ...own });
        // `required` says which numbers it takes.
        const onNumber = onChange as (typed: number | undefined) => Handled;
        to.listen(id, "change", ({ value: typed }) => toNumber(typed, options, onNumber));
      },
    }),
    (value) => typeof value === "number" || (value === undefined && options.required !== true),
  );
}

export const checkbox = (
  label: string,
  options: ChoiceOptions & ShortcutOptions & { readonly icon?: ScreenIcon | undefined } = {},
): NeedsValue<Part<"checkbox">, boolean> =>
  needsValue(
    (value, onChange) => ({
      type: "checkbox",
      ...keyed(options),
      [describe]: (id, to) => {
        const { show, icon, shortcut } = options;
        const own = defined({ ...common(id, to, label, String(value), options), show, icon, shortcut });
        to.add({ type: "checkbox", id, label, value, ...own });
        to.listen(id, "change", ({ value: checked }) => onChange(checked === true));
      },
    }),
    (value) => typeof value === "boolean",
  );

/** One of `choices`, which has the label of each: `{ all: "All", late: "Late ones" }`. */
export const select = <const Choice extends string>(
  label: string,
  choices: Readonly<Record<Choice, string>>,
  options: ChoiceOptions & ShortcutOptions = {},
): NeedsValue<Part<"select">, Choice, Choice | undefined> =>
  needsValue(
    (value, onChange) => ({
      type: "select",
      ...keyed(options),
      [describe]: (id, to) => {
        const { show, shortcut } = options;
        const offered = Object.entries<string>(choices).map(([key, name]) => ({ key, label: name }));
        to.add({
          type: "select",
          id,
          label,
          value: value ?? "",
          options: offered,
          ...defined({ ...common(id, to, label, value ?? "", options), show, shortcut }),
        });
        to.listen(id, "change", ({ value: chosen }) => {
          const isOffered = typeof chosen === "string" && Object.hasOwn(choices, chosen);
          return isOffered ? onChange(chosen as Choice) : undefined;
        });
      },
    }),
    (value) => value === undefined || (typeof value === "string" && Object.hasOwn(choices, value)),
  );
