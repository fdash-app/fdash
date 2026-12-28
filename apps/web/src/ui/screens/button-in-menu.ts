import type { ScreenElementOf } from "@fdash-app/contracts";
import type { MenuItem } from "@fdash-app/ui-kit";
import { type Drawing, needsPlugin } from "./drawing.ts";

type Shown = Omit<ScreenElementOf<"button">, "type" | "id">;

/** A button of the plugin as an item of a menu, whichever menu it is. */
export function buttonInMenu(
  { label, name, disabled, busy, shortcut, act, confirm }: Shown,
  { isAway, keysOf }: Pick<Drawing, "isAway" | "keysOf">,
): Omit<MenuItem, "id"> {
  const [keys] = keysOf(shortcut);
  return {
    label: name ?? label,
    disabled: disabled === true || busy === true,
    resting: isAway && needsPlugin({ act, confirm }),
    ...(keys === undefined ? {} : { shortcut: keys }),
  };
}
