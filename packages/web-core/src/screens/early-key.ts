import { bindingsOf, type KeyInput } from "@fdash-app/contracts";
import type { ScreenDescription } from "./description.ts";
import { isShortcutOf, namesOfPress, type ShortcutPlace } from "./shortcuts.ts";

/** How long a shortcut that was pressed before its screen is drawn is wanted still. */
export const EARLY_KEY_MS = 5000;

const HELD_WITH_OTHERS: readonly string[] = ["Control", "Shift", "Alt", "AltGraph", "Meta"];

/**
 * What waits for the first drawing of a screen after one more press: the last shortcut (`isEarly`), and any other key takes it back. Only
 * text after one with Ctrl or the like changes nothing, whatever letters are shortcuts: it is meant for the field that the first one opens.
 */
export function waitingAfter<T extends KeyInput>(
  waiting: T | undefined,
  press: T,
  isEarly: boolean,
): T | undefined {
  if (HELD_WITH_OTHERS.includes(press.key)) return waiting;
  if (waiting !== undefined && !isText(waiting) && isText(press)) return waiting;
  return isEarly ? press : undefined;
}

/** Whether a press waits: a shortcut of the plugin, but on none of `kept`, the keys that leave a screen that does not come. */
export const isEarly = (
  press: KeyInput,
  kept: ReadonlySet<string>,
  { screenId, keymap }: Pick<ShortcutPlace, "screenId" | "keymap">,
): boolean => !bindingsOf(press).some((chord) => kept.has(chord)) && isShortcutOf(press, screenId, keymap);

/** Whether a press would do something dangerous, which nobody meant who had not seen the screen. */
export function isDangerous(
  press: KeyInput,
  screen: ScreenDescription,
  place: Pick<ShortcutPlace, "screenId" | "keymap">,
): boolean {
  const names = namesOfPress(press, place);
  return [...screen.elements.values()].some(
    (element) =>
      "shortcut" in element &&
      element.shortcut !== undefined &&
      names.includes(element.shortcut) &&
      "style" in element &&
      element.style === "danger",
  );
}

/** A character, with AltGr also a sign, or the accent of the next letter; and what a field takes with it, Enter and Backspace. */
function isText({ key, ctrlKey, altKey, metaKey }: KeyInput): boolean {
  if (key === "Enter" || key === "Backspace") return !ctrlKey && !altKey && !metaKey;
  if (key === "Dead") return true;
  if ([...key].length !== 1 || metaKey) return false;
  return altKey ? !/^[A-Za-z0-9 ]$/.test(key) : !ctrlKey;
}
