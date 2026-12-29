import type { CommandLook } from "./command-look.ts";

/**
 * A group a command is listed in: menus show a group of two or more listed commands as a submenu
 * (`groupEntries`), flat lists of every command prefix its title (`groupedTitle`). A command, of fdash or
 * of a plugin, only names a category; modules make the groups of categories (`CoreModule.commandGroups`).
 */
export interface CommandGroup {
  readonly id: string;
  /** The submenu's title and icon. */
  readonly look: CommandLook;
}

/** The group of a category, or none. */
export type CategoryGroups = (category: string) => CommandGroup | undefined;

/** The commands, each that names a category in the group of the first of `groups` that has one for it. */
export function inCategories<Item extends { readonly category?: string; readonly group?: CommandGroup }>(
  commands: readonly Item[],
  groups: readonly CategoryGroups[],
): readonly Item[] {
  return commands.map((command) => {
    const { category } = command;
    if (category === undefined) return command;
    const group = groups.map((of) => of(category)).find((found) => found !== undefined);
    return group === undefined ? command : { ...command, group };
  });
}
