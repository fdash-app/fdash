import { KEPT_CHORDS, type PluginDto } from "@fdash-app/contracts";
import { pluginCommandId } from "../commands/plugin-command-id.ts";
import { DEFAULT_DESKTOP_KEYMAP, type KeymapBindings } from "./keymap.ts";
import { pluginShortcuts, shortcutKeymap } from "./plugin-shortcuts.ts";
import { isReservedChord } from "./reserved-chords.ts";

/**
 * The keys that what the plugins bring begins with, beside those of fdash (`DEFAULT_DESKTOP_KEYMAP`): their commands and the shortcuts
 * of their screens. A command holds everywhere, so it gets a key only when no command of fdash and none of a plugin before it (by id)
 * begins with it, and never one that the browser or a dialog needs. What the user set goes before all of them, as anywhere (`buildKeymap`).
 */
export function pluginKeymap(plugins: readonly PluginDto[]): KeymapBindings {
  const taken = new Set([...KEPT_CHORDS, ...Object.values(DEFAULT_DESKTOP_KEYMAP).flat()]);
  const commands = plugins
    .filter(({ status }) => status === "enabled")
    .toSorted((a, b) => (a.id < b.id ? -1 : 1))
    .flatMap((plugin) => plugin.commands)
    .map(({ id, keys }) => {
      const free = keys.filter((chord) => !taken.has(chord) && !isReservedChord(chord));
      for (const chord of free) taken.add(chord);
      return [pluginCommandId(id), free] as const;
    });
  return { ...Object.fromEntries(commands), ...shortcutKeymap(pluginShortcuts(plugins)) };
}
