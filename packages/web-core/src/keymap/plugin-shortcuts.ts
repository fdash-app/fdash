/**
 * Shortcuts that plugins name for their viewers, pages and screens (ADR-0060), all called screens here. They stand in the user's
 * `keymap` beside the commands, but hold only in their screen: so they never take a key from a command, and those of two screens may
 * have the same.
 */
import { KEPT_CHORDS, type PluginDto, type ShortcutKeys } from "@fdash-app/contracts";

const PREFIX = "shortcut.";

/** What a shortcut is called in the keymap. A name has no dot, so the rest is the id of its screen. */
export const shortcutId = (screenId: string, name: string): string => `${PREFIX}${screenId}.${name}`;

/** Where the keys of an id hold: in one screen, or `""` for a command. */
export const scopeOf = (id: string): string =>
  id.startsWith(PREFIX) ? id.slice(PREFIX.length, id.lastIndexOf(".")) : "";

/** The name that the plugin knows a shortcut by. */
export const shortcutName = (id: string): string => id.slice(id.lastIndexOf(".") + 1);

/** fdash keeps some keys in every screen, whatever is set for its shortcuts. */
export const isKept = (id: string, chord: string): boolean =>
  scopeOf(id) !== "" && KEPT_CHORDS.includes(chord);

export interface PluginShortcut {
  readonly id: string;
  readonly title: string;
  readonly keys: readonly string[];
  readonly screenId: string;
  /** Names the screen: "Shelf › Books". */
  readonly screenTitle: string;
}

/** The shortcuts of the plugins that are on, screen after screen. */
export function pluginShortcuts(plugins: readonly PluginDto[]): readonly PluginShortcut[] {
  return plugins
    .filter(({ status }) => status === "enabled")
    .flatMap(({ name, viewers = [], pages = [], screens = [] }) =>
      [...viewers, ...pages, ...screens].flatMap(({ id: screenId, title: screen, shortcuts = [] }) =>
        shortcuts.map(({ id, title, keys }) => ({
          id: shortcutId(screenId, id),
          title,
          keys,
          screenId,
          screenTitle: name === screen ? name : `${name} › ${screen}`,
        })),
      ),
    );
}

/** The keys that the shortcuts begin with. */
export const shortcutKeymap = (
  shortcuts: readonly PluginShortcut[],
): Readonly<Record<string, readonly string[]>> =>
  Object.fromEntries(shortcuts.map(({ id, keys }) => [id, keys]));

/** What the page of a viewer or a tab is told: the keys that run its shortcuts now, each at one of them. */
export const pageShortcuts = (
  { id, shortcuts }: { readonly id: string; readonly shortcuts: readonly string[] },
  { liveChordsOf }: { readonly liveChordsOf: (id: string) => readonly string[] },
): ShortcutKeys =>
  Object.fromEntries(shortcuts.map((name) => [name, [...liveChordsOf(shortcutId(id, name))]]));
