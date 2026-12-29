import type { MenuItem } from "@fdash-app/ui-kit";
import {
  type CommandLook,
  type CommandMenuKind,
  type Keymap,
  lookTitle,
  type MenuCommandEntry,
  type MenuState,
  menuEntries,
} from "@fdash-app/web-core";
import type { TFunction } from "i18next";
import { iconOf } from "./command-icon.ts";

/**
 * The items a menu shows (`menuEntries`, web-core): titles and icons as the state selects them,
 * whether they can run now and the keymap's shortcut hints.
 */
export function drawnMenu(
  t: TFunction,
  menu: CommandMenuKind,
  state: MenuState,
  keymap: Pick<Keymap, "liveChordsOf">,
): readonly MenuItem[] {
  const item = (entry: MenuCommandEntry): MenuItem => ({
    id: entry.commandId,
    label: lookTitle(t, entry.look),
    icon: iconOf(entry.look),
    disabled: !entry.enabled,
    ...(entry.shortcut === null ? {} : { shortcut: entry.shortcut }),
    ...(entry.separatorBefore === true ? { separatorBefore: true } : {}),
    ...(entry.attention === undefined ? {} : { attention: t(entry.attention) }),
  });
  const titled = { ...state, titleOf: (look: CommandLook) => lookTitle(t, look) };
  return menuEntries(menu, titled, keymap.liveChordsOf).map((entry) =>
    entry.kind === "command"
      ? item(entry)
      : {
          id: `group:${entry.id}`,
          label: lookTitle(t, entry.look),
          icon: iconOf(entry.look),
          disabled: !entry.children.some((child) => child.enabled),
          children: entry.children.map(item),
          ...(entry.separatorBefore === true ? { separatorBefore: true } : {}),
        },
  );
}
