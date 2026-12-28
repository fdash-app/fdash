import type { InBarOptions } from "./in-bar.ts";
import { describe, type Handled, keyed, type Part, type PartOptions, type ShortcutOptions } from "./part.ts";
import { keyActOf } from "./text-view.ts";
import { defined, flag } from "./wire.ts";

interface EveryButtonOptions extends PartOptions, InBarOptions, ShortcutOptions {
  readonly disabled?: boolean | undefined;
  /** What a screen reader says and a tooltip shows, when the label is only a sign such as "↑". */
  readonly name?: string | undefined;
}

interface PressedOnce {
  /**
   * `primary`: what the user most likely wants; Enter in a field beside it and Ctrl+Enter press it. `danger`: it cannot
   * be taken back.
   */
  readonly style?: "primary" | "danger" | undefined;
  /** Asked before the handler runs: "Delete 3 files?" */
  readonly confirm?: string | undefined;
  readonly repeats?: false | undefined;
}

interface PressedAgain {
  /**
   * While the user holds the key down the button is pressed again and again (plugin API 0.6.3), each time once the handler is done:
   * for steps through files or records. Without it a held key counts once. Not with `confirm` or `danger`, and not for a button
   * in a row, where it means nothing.
   */
  readonly repeats: boolean | undefined;
  readonly style?: "primary" | undefined;
  readonly confirm?: undefined;
}

export type ButtonOptions = EveryButtonOptions & (PressedOnce | PressedAgain);

export const inRow = Symbol("inRow");

/** A button by itself or of a row, which has what it says and does in its own list. */
export interface ButtonPart extends Part<"button"> {
  readonly [inRow]: RowButton;
}

interface RowButton {
  readonly says: {
    readonly label: string;
    readonly style?: "primary" | "danger";
    readonly name?: string;
    readonly disabled?: true;
    readonly confirm?: string;
  };
  readonly onPress: () => Handled;
}

/**
 * While its handler works the button is busy, and when it fails the reason stands at it. `view.findNext` and the like in place of a
 * handler are done by fdash itself, also while the plugin is busy.
 */
export function button(label: string, onPress: () => Handled, options: ButtonOptions = {}): ButtonPart {
  const { style, name, disabled, confirm, inBar, shortcut, repeats } = options;
  // JavaScript has no types to refuse it.
  const isDangerous = confirm !== undefined || (style as string | undefined) === "danger";
  if (repeats === true && isDangerous)
    throw new Error(`The button '${label}' asks first or is dangerous, so a held key must not repeat it`);
  const says = { label, ...defined({ style, name, disabled: flag(disabled), confirm }) };
  return {
    type: "button",
    ...keyed(options),
    [inRow]: { says, onPress },
    [describe]: (id, to) => {
      // Who asks first wants the press for a handler.
      const own = isDangerous ? undefined : keyActOf(onPress);
      const act = own && { view: to.numberOf(own.view), do: own.do };
      to.add({
        type: "button",
        id,
        ...says,
        ...defined({ inBar, shortcut, act, repeats: flag(repeats) }),
        ...to.pressState(label, id),
      });
      if (act === undefined) to.listen(id, "press", onPress);
    },
  };
}
