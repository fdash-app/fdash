import type { CommandGroup } from "./command-group.ts";
import { commandLook, type LookSource, lookTitle } from "./command-look.ts";

/**
 * A command's title in flat lists of every command (the keyboard shortcuts page, a palette):
 * "Group › Title" for a command listed in a group's submenu, else its title, as `commandTitle`
 * gives it. A command with a short title for that submenu has a whole title that needs no group
 * before it ("New folder").
 */
export function groupedTitle(
  translate: (key: string) => string,
  command: (LookSource & { readonly group?: CommandGroup }) | undefined,
  fallback: string,
): string {
  const title = lookTitle(translate, commandLook(command, fallback));
  const group = command?.group;
  const whole = command?.shortTitle !== undefined || command?.shortTitleKey !== undefined;
  return group === undefined || whole ? title : `${lookTitle(translate, group.look)} › ${title}`;
}
