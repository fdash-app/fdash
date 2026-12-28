import { OWN_SHORTCUTS } from "@fdash-app/contracts";
import { characterOf, chordOf, type KeyInput } from "../keymap/chord.ts";
import type { Keymap } from "../keymap/keymap.ts";
import { shortcutId, shortcutName } from "../keymap/plugin-shortcuts.ts";
import { arranged, isPressable } from "./arrangement.ts";
import { childrenOf, elementOf, type ScreenDescription } from "./description.ts";

/** The keys of fdash's own shortcuts, first the one that shows. On a Mac Cmd does what Ctrl does. */
const OWN_KEYS: Readonly<Record<(typeof OWN_SHORTCUTS)[number], readonly string[]>> = {
  undo: ["Ctrl+Z"],
  redo: ["Ctrl+Y", "Ctrl+Shift+Z"],
  done: ["Ctrl+Enter", "Ctrl+NumpadEnter"],
};

/** What moves in a text or changes it, whatever is held with it. */
const EDITS =
  /^(?:(?:Ctrl|Alt|Shift|Meta)\+)*(?:Arrow(?:Up|Down|Left|Right)|Home|End|Backspace|Delete|Insert)$/;
const ON_CLIPBOARD = /^(?:Ctrl\+)?(?:Shift\+)?(?:Meta\+)?[ACVXYZ]$/;

/** Whether a field with the focus needs a press itself: it types something, or edits the text. */
function isOfField(press: KeyInput, chord: string): boolean {
  if (/(?:^|\+)F\d+$/.test(chord)) return false;
  if (!press.ctrlKey && !press.altKey && !press.metaKey) return true;
  // AltGr, and Option on a Mac, type signs and letters that no chord is written with, and accents for the next letter ("Dead").
  const types =
    press.altKey &&
    (press.key === "Dead" || ([...press.key].length === 1 && !/^[A-Za-z0-9 ]$/.test(press.key)));
  return types || EDITS.test(chord) || ON_CLIPBOARD.test(chord);
}

/**
 * Which shortcut of a screen a press is for, by its name: one of the plugin's, by the keys it has in the keymap, else one of fdash's
 * own. `isTyping`: the focus is in a field, which keeps what it needs.
 */
export function shortcutOf(
  press: KeyInput,
  isTyping: boolean,
  screenId: string,
  keymap: Pick<Keymap, "shortcutFor">,
): string | undefined {
  const chord = chordOf(press);
  if (chord === null || (isTyping && isOfField(press, chord))) return undefined;
  const id = keymap.shortcutFor(screenId, chord) ?? keymap.shortcutFor(screenId, characterOf(press) ?? "");
  if (id !== undefined) return shortcutName(id);
  // Field by field: an event of the browser has nothing to spread.
  const { code, key, ctrlKey, altKey, shiftKey, metaKey } = press;
  const own = chordOf({ code, key, ctrlKey: ctrlKey || metaKey, altKey, shiftKey, metaKey: false }) ?? "";
  return OWN_SHORTCUTS.find((name) => OWN_KEYS[name].includes(own));
}

/** The keys of a shortcut, to show at its element; the first one is the usual one. */
export function shortcutKeys(
  name: string | undefined,
  screenId: string,
  keymap: Pick<Keymap, "chordsOf">,
): readonly string[] {
  if (name === undefined) return [];
  const own = OWN_SHORTCUTS.find((one) => one === name);
  return own === undefined ? keymap.chordsOf(shortcutId(screenId, name)) : OWN_KEYS[own];
}

/** What the keys of a shortcut do now. */
export type ShortcutAct =
  | { readonly do: "press"; readonly id: string }
  /** Changes a check box. */
  | { readonly do: "toggle"; readonly id: string }
  /** The plugin hears the name. */
  | { readonly do: "tell"; readonly name: string }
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
  const heard = elementOf(screen, "root", "screen")?.shortcuts ?? [];
  if (dialog === undefined && heard.includes(name)) return { do: "tell", name };
  return OWN_SHORTCUTS.some((own) => own === name) ? undefined : { do: "nothing" };
}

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
