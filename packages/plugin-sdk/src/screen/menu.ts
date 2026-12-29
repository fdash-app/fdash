import type { SCREEN_MENU_PARTS } from "@fdash-app/contracts";
import { describe, keyed, type Part, type PartOptions, type Parts } from "./part.ts";
import { defined } from "./wire.ts";

/** What may stand in a menu. */
export type MenuPart = Part<(typeof SCREEN_MENU_PARTS)[number]>;

export interface MenuOptions extends PartOptions {
  /** What it is called for those who do not see it; worth it where a screen has several. */
  readonly label?: string | undefined;
}

/**
 * Actions in one line, which decides by itself which of them are seen in the room it has. It may stand in a bar, in the header or
 * anywhere on the screen. An action with an `icon` shows as that alone. `show` says of each whether it is always seen, or never but behind
 * the three dots at the end; the others are seen while there is room, and the last ones go behind the dots first. There a check box has a
 * tick, and a select or a filter is an entry that opens its options.
 */
export const menu = (parts: Parts<MenuPart>, options: MenuOptions = {}): Part<"menu"> => ({
  type: "menu",
  ...keyed(options),
  [describe]: (id, to) =>
    to.add({ type: "menu", id, children: to.children(id, parts), ...defined({ label: options.label }) }),
});

/** A line between two groups of a `ui.menu`, behind its dots. */
export const separator = (): Part<"separator"> => ({
  type: "separator",
  [describe]: (id, to) => to.add({ type: "separator", id }),
});
