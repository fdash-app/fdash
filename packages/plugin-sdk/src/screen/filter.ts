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
 * seven take `ui.select`. A choice that is `undefined` is not there now; a state that has it, or one that is not named here, shows
 * nothing chosen.
 */
export const filter = <const Choice extends string>(
  label: string,
  choices: Readonly<Record<Choice, string | FilterChoice | undefined>>,
  options: FilterOptions = {},
): NeedsValue<Part<"filter">, Choice, Choice, string> => {
  const isOffered = (value: unknown): value is Choice =>
    typeof value === "string" && Object.hasOwn(choices, value) && choices[value as Choice] !== undefined;
  return needsValue(
    (value, onChange) => ({
      type: "filter",
      ...keyed(options),
      [describe]: (id, to) => {
        const offered = Object.entries<string | FilterChoice | undefined>(choices).flatMap(
          ([key, choice]) => {
            if (choice === undefined) return [];
            if (typeof choice === "string") return { key, label: choice };
            return { key, label: choice.label, ...defined({ count: choice.count, tone: choice.tone }) };
          },
        );
        if (offered.length === 0)
          throw new Error(`The filter '${label}' has no choices; leave it out while there are none`);
        to.add({
          type: "filter",
          id,
          label,
          value,
          options: offered,
          ...defined({ disabled: flag(options.disabled), inBar: options.inBar }),
        });
        to.listen(id, "change", ({ value: chosen }) => (isOffered(chosen) ? onChange(chosen) : undefined));
      },
    }),
    isOffered,
  );
};
