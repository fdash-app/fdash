import type { UserSettingsDto } from "@fdash-app/contracts";
import {
  buildKeymap,
  DEFAULT_DESKTOP_KEYMAP,
  type Keymap,
  knownOverrides,
  pluginShortcuts,
  shortcutKeymap,
} from "@fdash-app/web-core";
import { useMemo } from "react";
import { usePluginList } from "../plugins/use-plugin-list.ts";

/**
 * The keymap in force: the default desktop keymap and the keys of the plugins' shortcuts, with the user's overrides for those that
 * exist (`knownOverrides`; an override of a command no longer registered is ignored).
 */
export function useKeymap(
  overrides: UserSettingsDto["keymap"],
  registry: { get(id: string): unknown },
): Keymap {
  const plugins = usePluginList().data;
  return useMemo(() => {
    const defaults = { ...DEFAULT_DESKTOP_KEYMAP, ...shortcutKeymap(pluginShortcuts(plugins ?? [])) };
    return buildKeymap(
      defaults,
      knownOverrides(defaults, overrides, (id) => registry.get(id) !== undefined),
    );
  }, [overrides, registry, plugins]);
}
