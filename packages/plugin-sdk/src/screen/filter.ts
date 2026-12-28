import type { ScreenTone } from "@fdash-app/contracts";
import type { InBarOptions } from "./in-bar.ts";
import { describe, keyed, type Part, type PartOptions } from "./part.ts";
import { type NeedsValue, needsValue } from "./state.ts";
import { defined, flag } from "./wire.ts";

/** One of the choices of a filter. */
export interface FilterChoice {
  readonly label: string;
  readonly count?: number | undefined;
  readonly tone?: ScreenTone | undefined;
}

export interface FilterOptions extends PartOptions, InBarOptions {
  readonly disabled?: boolean | undefined;
}

/**
 * A few choices that all show, with how much there is of each: `{ all: "All", late: { label: "Late", count: 3 } }`. For more than
 * seven take `ui.select`.
 */
export const filter = <const Choice extends string>(
  label: string,
  choices: Readonly<Record<Choice, string | FilterChoice>>,
  options: FilterOptions = {},
): NeedsValue<Part<"filter">, Choice> =>
  needsValue(
    (value, onChange) => ({
      type: "filter",
      ...keyed(options),
      [describe]: (id, to) => {
        const offered = Object.entries<string | FilterChoice>(choices).map(([key, choice]) => {
          if (typeof choice === "string") return { key, label: choice };
          return { key, label: choice.label, ...defined({ count: choice.count, tone: choice.tone }) };
        });
        to.add({
          type: "filter",
          id,
          label,
          value,
          options: offered,
          ...defined({ disabled: flag(options.disabled), inBar: options.inBar }),
        });
        to.listen(id, "change", ({ value: chosen }) => {
          const isOffered = typeof chosen === "string" && Object.hasOwn(choices, chosen);
          return isOffered ? onChange(chosen as Choice) : undefined;
        });
      },
    }),
    (value) => typeof value === "string" && Object.hasOwn(choices, value),
  );
