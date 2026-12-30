/**
 * How a menu of commands is divided: groups with a separator between them, and in a group commands
 * and submenus of commands. A fixed menu is described once in this form (`TAB_MENU`), and a module's
 * entries are put into it at the place they name; `menuEntries` draws the lines and decides what is
 * listed now.
 */
import type { CommandIcon } from "./command-icons.ts";

/**
 * A command with the title it has at this place of the menu, where the menu says the rest: a short one under a
 * submenu's title ("Move tab" › "Left"), or in the menu of a tab, which is about that tab ("Open with…").
 * A command whose title depends on its state (`variants`, as Lock and Unlock tab) is not named this way:
 * the title here would always hide it.
 */
export interface TitledCommand {
  readonly commandId: string;
  /** i18next key of the title here; everywhere else the command keeps its full one. */
  readonly titleKey: string;
}

/** Commands that belong together, listed under one entry. */
export interface MenuSubmenu {
  /** Unique in the menu. */
  readonly id: string;
  readonly titleKey: string;
  readonly icon: CommandIcon;
  readonly items: readonly TitledCommand[];
}

/** An entry of a menu: a command by its id (with its own title, or one of this menu), or a submenu. */
export type MenuPart = string | TitledCommand | MenuSubmenu;

/** The groups of a menu, in order. */
export type MenuLayout = readonly (readonly MenuPart[])[];

/** Where an entry goes: beside the command with this id, in its group. */
export type MenuPlace = { readonly after: string } | { readonly before: string };

/** The commands of a part of a menu, in order. */
export function partCommandIds(part: MenuPart): readonly string[] {
  if (typeof part === "string") return [part];
  return "items" in part ? part.items.map((item) => item.commandId) : [part.commandId];
}

/** The commands of a menu, in order, those of its submenus at the submenu's place. */
export function layoutCommandIds(layout: MenuLayout): readonly string[] {
  return layout.flat().flatMap(partCommandIds);
}

/** The menu with `part` at `place`; at the end of the last group when the menu has no such command. */
export function withPart(layout: MenuLayout, part: MenuPart, place: MenuPlace): MenuLayout {
  const beside = "after" in place ? place.after : place.before;
  const holds = (group: readonly MenuPart[]) => group.findIndex((it) => partCommandIds(it).includes(beside));
  const found = layout.findIndex((group) => holds(group) !== -1);
  const target = found === -1 ? layout.length - 1 : found;
  return layout.map((group, index) => {
    if (index !== target) return group;
    const at = found === -1 ? group.length : holds(group) + ("after" in place ? 1 : 0);
    return [...group.slice(0, at), part, ...group.slice(at)];
  });
}

/**
 * The menu with the commands that are listed now. A submenu left with one command is that command
 * itself, with its full title (as a category of plugin commands, `groupEntries`), one left with none
 * is gone.
 */
export function listedLayout(layout: MenuLayout, isListed: (commandId: string) => boolean): MenuLayout {
  return layout.map((group) =>
    group.flatMap((part): readonly MenuPart[] => {
      if (typeof part === "string") return isListed(part) ? [part] : [];
      if (!("items" in part)) return isListed(part.commandId) ? [part] : [];
      const items = part.items.filter((item) => isListed(item.commandId));
      return items.length > 1 ? [{ ...part, items }] : items.map((item) => item.commandId);
    }),
  );
}
