import {
  type KeyInput,
  OWN_SHORTCUTS,
  ownShortcutKeys,
  pressedShortcuts,
  type ScreenElementOf,
} from "@fdash-app/contracts";
import type { Keymap } from "../keymap/keymap.ts";
import { shortcutId, shortcutName } from "../keymap/plugin-shortcuts.ts";
import { arranged, isPressable } from "./arrangement.ts";
import { childrenOf, elementOf, type ScreenDescription } from "./description.ts";

/** Where the shortcuts of a screen are asked for. */
export interface ShortcutPlace {
  readonly screen: ScreenDescription;
  /** What keys may act on now (`inFront`). */
  readonly front: ReadonlySet<string>;
  readonly screenId: string;
  readonly keymap: Pick<Keymap, "shortcutFor">;
}

/**
 * Which shortcut of a screen a press is for, by its name: the first one that is there to use, else the first (`pressedShortcuts`).
 * `isTyping`: the focus is in a field.
 */
export function shortcutOf(press: KeyInput, isTyping: boolean, place: ShortcutPlace): string | undefined {
  const names = namesOf(press, isTyping, place);
  const isThere = (name: string) =>
    hasShortcut(place, name) || (name === "done" && primaryOf(place) !== undefined);
  return names.find(isThere) ?? names[0];
}

/**
 * Which shortcut an Enter in a field is for. A field leaves only one with a modifier, and only where the screen has the shortcut now;
 * any other one is the field's. Several lines keep Shift+Enter, which begins one, and Ctrl+Enter (Cmd) where it submits them.
 */
export function shortcutOfEnter(
  press: KeyInput,
  { multiline, submits }: Pick<ScreenElementOf<"textField">, "multiline" | "submits">,
  place: ShortcutPlace,
): string | undefined {
  const { ctrlKey, altKey, shiftKey, metaKey } = press;
  const isWithCtrl = ctrlKey || metaKey;
  if (!isWithCtrl && !altKey && !shiftKey) return undefined;
  const isOfLines = isWithCtrl ? !shiftKey && submits === true : shiftKey;
  if (multiline === true && !altKey && isOfLines) return undefined;
  return namesOf(press, false, place).find((name) => hasShortcut(place, name));
}

const namesOf = (press: KeyInput, isTyping: boolean, { screenId, keymap }: ShortcutPlace) =>
  pressedShortcuts(press, isTyping, (chord) => {
    const id = keymap.shortcutFor(screenId, chord);
    return id === undefined ? undefined : shortcutName(id);
  });

/** Whether an element in front, or the plugin itself, has it. */
const hasShortcut = (place: ShortcutPlace, name: string): boolean =>
  withShortcut(place.screen, place.front, name) !== undefined || hears(place, name);

/** Whether the plugin does it itself: not under a dialog, and not in the place of an element that is only covered. */
function hears({ screen }: ShortcutPlace, name: string): boolean {
  const heard = elementOf(screen, "root", "screen")?.shortcuts ?? [];
  return heard.includes(name) && arranged(screen).dialog === undefined && !isAtElement(screen, name);
}

/** Whether an element of the screen has it, covered or not. One that the user closed is known still, but not of the screen. */
function isAtElement(screen: ScreenDescription, name: string, ids: readonly string[] = ["root"]): boolean {
  if (withShortcut(screen, ids, name) !== undefined) return true;
  return ids.some((id) => {
    const element = screen.elements.get(id);
    return element !== undefined && isAtElement(screen, name, childrenOf(element));
  });
}

/** The main button, unless it is covered. */
function primaryOf({ screen, front }: ShortcutPlace): string | undefined {
  const { primary } = arranged(screen);
  return front.has(primary ?? "") ? primary : undefined;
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
 * An element in front with the shortcut goes first, then what the plugin does itself. `undefined`: one of fdash's own that this screen
 * has no use for, so the press is not the screen's.
 */
export function shortcutAct(place: ShortcutPlace, name: string): ShortcutAct | undefined {
  const { screen, front } = place;
  const id = withShortcut(screen, front, name) ?? (name === "done" ? primaryOf(place) : undefined);
  if (id !== undefined) {
    const checkbox = elementOf(screen, id, "checkbox");
    if (checkbox !== undefined) return checkbox.disabled === true ? { do: "nothing" } : { do: "toggle", id };
    return isPressable(screen, id) ? { do: "press", id } : { do: "nothing" };
  }
  if (hears(place, name)) {
    const { repeats = [] } = elementOf(screen, "root", "screen") ?? {};
    return { do: "tell", name, ...(repeats.includes(name) ? { repeats: true } : {}) };
  }
  const isOwn = OWN_SHORTCUTS.some((own) => own === name);
  return isOwn && !isAtElement(screen, name) ? undefined : { do: "nothing" };
}

/** Whether a held key does it again and again. Something dangerous never, whatever the plugin says. */
export const repeatsHeld = ({
  repeats,
  confirm,
  style,
}: Partial<Pick<ScreenElementOf<"button">, "repeats" | "confirm" | "style">>): boolean =>
  repeats === true && confirm === undefined && style !== "danger";

function withShortcut(screen: ScreenDescription, ids: Iterable<string>, name: string): string | undefined {
  for (const id of ids) {
    const element = screen.elements.get(id);
    if (element !== undefined && "shortcut" in element && element.shortcut === name) return id;
  }
  return undefined;
}
