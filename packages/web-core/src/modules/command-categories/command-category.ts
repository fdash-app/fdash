import {
  isWellKnownCategory,
  type PluginDto,
  resolveCommandCategories,
  type WellKnownCommandCategory,
} from "@fdash-app/contracts";
import type { CategoryGroups, CommandGroup } from "../../commands/command-group.ts";
import type { CommandLook } from "../../commands/command-look.ts";
import { WELL_KNOWN_CATEGORY_LOOKS } from "./well-known.ts";

/** The icon of a category nobody gave one. */
const GENERIC_CATEGORY_ICON = "category";

function wellKnownLook(id: WellKnownCommandCategory): CommandLook {
  return { ...WELL_KNOWN_CATEGORY_LOOKS[id], fromPlugin: false };
}

/**
 * The categories of the given plugins' commands, by category id (contracts
 * `resolveCommandCategories`: a well-known category wins, then the first declaration by plugin
 * id, else a title made from the id), as command groups.
 */
export function pluginCategories(plugins: readonly PluginDto[]): ReadonlyMap<string, CommandGroup> {
  const resolved = resolveCommandCategories(
    plugins.map((plugin) => ({
      pluginId: plugin.id,
      declared: plugin.categories ?? [],
      used: plugin.commands.flatMap((command) => (command.category === undefined ? [] : [command.category])),
    })),
  );
  const categories = new Map<string, CommandGroup>();
  for (const [id, category] of resolved.byId) {
    const look: CommandLook =
      category.kind === "wellKnown"
        ? wellKnownLook(category.id)
        : category.kind === "declared"
          ? {
              titleKey: id,
              title: category.declaration.title,
              icon: GENERIC_CATEGORY_ICON,
              ...(category.declaration.iconSvg === undefined
                ? {}
                : { iconSvg: category.declaration.iconSvg }),
              fromPlugin: true,
            }
          : { titleKey: id, title: category.title, icon: GENERIC_CATEGORY_ICON, fromPlugin: true };
    categories.set(id, { id, look });
  }
  return categories;
}

/**
 * The module's `commandGroups`: the group of each category, what plugins declare of it, and every
 * well-known one, as a command of fdash names one without any plugin.
 */
export function categoryGroups(plugins: readonly PluginDto[]): CategoryGroups {
  const categories = pluginCategories(plugins);
  return (id) =>
    categories.get(id) ?? (isWellKnownCategory(id) ? { id, look: wellKnownLook(id) } : undefined);
}
