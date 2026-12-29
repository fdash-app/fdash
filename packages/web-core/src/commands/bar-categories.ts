/**
 * The categories on the phone's action bar: where a command of fdash that names a category stands in
 * the bar's list, the category stands, once it has two or more commands to offer. What the user put in
 * the list themselves (a plugin's command) stays at its own place and is not among them, as in More.
 */
import type { CommandGroup } from "./command-group.ts";
import { isPluginCommandId } from "./plugin-command-id.ts";

export interface BarCategory {
  readonly group: CommandGroup;
  /** fdash's command at whose place it stands. */
  readonly commandId: string;
  /** Its commands: fdash's of the bar's list, then the plugins'. */
  readonly commandIds: readonly string[];
}

export interface BarCategories {
  /** By the command at whose place each stands. */
  readonly categories: ReadonlyMap<string, BarCategory>;
  /** Further commands of fdash of those categories, which have no place of their own then. */
  readonly absorbed: ReadonlySet<string>;
}

/**
 * The categories of `ids`, what the bar lists now; `listed` is the whole list of the mode, with what
 * does not show.
 */
export function barCategories(
  ids: readonly string[],
  listed: readonly string[],
  input: {
    readonly isEnabled: (commandId: string) => boolean;
    readonly groupOf?: ((commandId: string) => CommandGroup | undefined) | undefined;
    readonly pluginCommandIds?: readonly string[] | undefined;
  },
): BarCategories {
  const { groupOf, isEnabled, pluginCommandIds = [] } = input;
  const categories = new Map<string, BarCategory>();
  const absorbed = new Set<string>();
  if (groupOf === undefined) return { categories, absorbed };
  const unplaced = pluginCommandIds.filter((id) => !listed.includes(id) && isEnabled(id));
  const seen = new Set<string>();
  for (const id of ids) {
    const group = isPluginCommandId(id) ? undefined : groupOf(id);
    if (group === undefined || seen.has(group.id)) continue;
    seen.add(group.id);
    const inGroup = (other: string) => groupOf(other)?.id === group.id;
    const own = ids.filter((other) => !isPluginCommandId(other) && inGroup(other));
    const commandIds = [...own, ...unplaced.filter(inGroup)];
    if (commandIds.length < 2) continue;
    categories.set(id, { group, commandId: id, commandIds });
    for (const other of own.slice(1)) absorbed.add(other);
  }
  return { categories, absorbed };
}
