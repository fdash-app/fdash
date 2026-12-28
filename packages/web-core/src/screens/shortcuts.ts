import {
  type KeyInput,
  OWN_SHORTCUTS,
  ownShortcutKeys,
  pressedShortcut,
  type ScreenElementOf,
} from "@fdash-app/contracts";
import type { Keymap } from "../keymap/keymap.ts";
import { shortcutId, shortcutName } from "../keymap/plugin-shortcuts.ts";
import { arranged, isPressable } from "./arrangement.ts";
import { childrenOf, elementOf, type ScreenDescription } from "./description.ts";

/** Which shortcut of a screen a press is for, by its name (`pressedShortcut`). `isTyping`: the focus is in a field. */
export function shortcutOf(
  press: KeyInput,
  isTyping: boolean,
  screenId: string,
  keymap: Pick<Keymap, "shortcutFor">,
): string | undefined {
  return pressedShortcut(press, isTyping, (chord) => {
    const id = keymap.shortcutFor(screenId, chord);
    return id === undefined ? undefined : shortcutName(id);
  });
}

/** The keys of a shortcut, to show at its element; the first one is the usual one. */
export function shortcutKeys(
  name: string | undefined,
  screenId: string,
  keymap: Pick<Keymap, "liveChordsOf">,
): readonly string[] {
  if (name === undefined) return [];
  return ownShortcutKeys(name) ?? keymap.liveChordsOf(shortcutId(screenId, name));
}

/** What the keys of a shortcut do now. */
export type ShortcutAct =
  | { readonly do: "press"; readonly id: string }
  /** Changes a check box. */
  | { readonly do: "toggle"; readonly id: string }
  /** The plugin hears the name. */
  | { readonly do: "tell"; readonly name: string; readonly repeats?: true }
  /** The keys are the screen's, but what they are for cannot be used now. */
  | { readonly do: "nothing" };

/**
 * An element with the shortcut goes first, in an open dialog only its own; then what the plugin does itself. `undefined`: one of
 * fdash's own that this screen has no use for, so the press is not the screen's.
 */
export function shortcutAct(screen: ScreenDescription, name: string): ShortcutAct | undefined {
  const { dialog, primary } = arranged(screen);
  const id = withShortcut(screen, [dialog ?? "root"], name) ?? (name === "done" ? primary : undefined);
  if (id !== undefined) {
    const checkbox = elementOf(screen, id, "checkbox");
    if (checkbox !== undefined) return checkbox.disabled === true ? { do: "nothing" } : { do: "toggle", id };
    return isPressable(screen, id) ? { do: "press", id } : { do: "nothing" };
  }
  const { shortcuts: heard = [], repeats = [] } = elementOf(screen, "root", "screen") ?? {};
  if (dialog === undefined && heard.includes(name))
    return { do: "tell", name, ...(repeats.includes(name) ? { repeats: true } : {}) };
  return OWN_SHORTCUTS.some((own) => own === name) ? undefined : { do: "nothing" };
}

/** Whether a held key does it again and again. Something dangerous never, whatever the plugin says. */
export const repeatsHeld = ({
  repeats,
  confirm,
  style,
}: Partial<Pick<ScreenElementOf<"button">, "repeats" | "confirm" | "style">>): boolean =>
  repeats === true && confirm === undefined && style !== "danger";

function withShortcut(screen: ScreenDescription, ids: readonly string[], name: string): string | undefined {
  for (const id of ids) {
    const element = screen.elements.get(id);
    if (element === undefined) continue;
    if ("shortcut" in element && element.shortcut === name) return id;
    const inside = withShortcut(screen, childrenOf(element), name);
    if (inside !== undefined) return inside;
  }
  return undefined;
}
