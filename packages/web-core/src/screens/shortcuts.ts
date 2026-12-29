import {
  bindingsOf,
  type KeyInput,
  OWN_SHORTCUTS,
  ownShortcutKeys,
  pressedShortcuts,
  type ScreenElementOf,
} from "@fdash-app/contracts";
import type { Keymap } from "../keymap/keymap.ts";
import { shortcutId, shortcutName } from "../keymap/plugin-shortcuts.ts";
import { arranged } from "./arrangement.ts";
import { elementOf, type ScreenDescription } from "./description.ts";
import { isPressable, type ScreenFront } from "./front.ts";

/** Where the shortcuts of a screen are asked for. */
export interface ShortcutPlace {
  readonly screen: ScreenDescription;
  /** What keys may act on now (`frontOf`). */
  readonly front: ScreenFront;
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
    hasShortcut(place, name) || (name === "done" && place.front.primary !== undefined);
  return names.find(isThere) ?? names[0];
}

/**
 * Which shortcut an Enter in a field is for. A field leaves only one with a modifier, and only where the screen has the shortcut now;
 * any other one is the field's. Several lines keep Shift+Enter, which begins one, and Ctrl+Enter (Cmd) where it submits them.
 */
export function shortcutOfEnter(
  press: KeyInput,
  { multiline, submits, act }: Pick<ScreenElementOf<"textField">, "multiline" | "submits" | "act">,
  place: ShortcutPlace,
): string | undefined {
  const { ctrlKey, altKey, shiftKey, metaKey } = press;
  const isWithCtrl = ctrlKey || metaKey;
  if (!isWithCtrl && !altKey && !shiftKey) return undefined;
  const isOfLines = isWithCtrl ? !shiftKey && (submits === true || act !== undefined) : shiftKey;
  if (multiline === true && !altKey && isOfLines) return undefined;
  return namesOf(press, false, place).find((name) => hasShortcut(place, name));
}

const namesOf = (press: KeyInput, isTyping: boolean, { screenId, keymap }: ShortcutPlace) =>
  pressedShortcuts(press, isTyping, (chord) => nameIn(screenId, keymap, chord));

function nameIn(screenId: string, keymap: ShortcutPlace["keymap"], chord: string): string | undefined {
  const id = keymap.shortcutFor(screenId, chord);
  return id === undefined ? undefined : shortcutName(id);
}

/** Whether the plugin gave a press to this screen, which may not be drawn yet. Not of fdash's own ones: those may be for the rest of fdash. */
export const isShortcutOf = (press: KeyInput, screenId: string, keymap: ShortcutPlace["keymap"]): boolean =>
  namesOfPress(press, { screenId, keymap }).length > 0;

/** The plugin's names of the shortcuts that a press is one of in this screen. */
export const namesOfPress = (
  press: KeyInput,
  { screenId, keymap }: Pick<ShortcutPlace, "screenId" | "keymap">,
): readonly string[] => bindingsOf(press).flatMap((chord) => nameIn(screenId, keymap, chord) ?? []);

/** Whether an element in front, or the plugin itself, has it. */
const hasShortcut = (place: ShortcutPlace, name: string): boolean =>
  elementFor(place, name) !== undefined || hears(place, name);

/** What the user goes into to type or to choose: the keys only put the focus there. */
const ENTERED: ReadonlySet<string | undefined> = new Set(["textField", "select", "filter"]);

/** The element in front that has it, else a field in a folded section, which opens for it. */
function elementFor({ screen, front }: ShortcutPlace, name: string): string | undefined {
  const fields = [...front.foldedAway].filter((id) => ENTERED.has(screen.elements.get(id)?.type));
  return withShortcut(screen, front.ids, name) ?? withShortcut(screen, fields, name);
}

/** Whether the plugin does it itself: not under a dialog, and not in the place of an element that is only covered. */
function hears({ screen, front }: ShortcutPlace, name: string): boolean {
  const heard = elementOf(screen, "root", "screen")?.shortcuts ?? [];
  const isCovered = withShortcut(screen, front.covered, name) !== undefined;
  return heard.includes(name) && arranged(screen).dialog === undefined && !isCovered;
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
  /** The user goes into a field, a select or a filter (`ScreenSession.goTo`). */
  | { readonly do: "goTo"; readonly id: string }
  /** Opens the page of a link, outside of fdash. */
  | { readonly do: "open"; readonly id: string }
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
  const id = elementFor(place, name) ?? (name === "done" ? front.primary : undefined);
  if (id !== undefined) {
    const element = screen.elements.get(id);
    if (element?.type === "link") return { do: "open", id };
    if (element?.type === "checkbox" || ENTERED.has(element?.type)) {
      const isOff = element !== undefined && "disabled" in element && element.disabled === true;
      return isOff ? { do: "nothing" } : { do: element?.type === "checkbox" ? "toggle" : "goTo", id };
    }
    return isPressable(screen, id) ? { do: "press", id } : { do: "nothing" };
  }
  if (hears(place, name)) {
    const { repeats = [] } = elementOf(screen, "root", "screen") ?? {};
    return { do: "tell", name, ...(repeats.includes(name) ? { repeats: true } : {}) };
  }
  const isOwn = OWN_SHORTCUTS.some((own) => own === name);
  return isOwn && withShortcut(screen, front.covered, name) === undefined ? undefined : { do: "nothing" };
}

/** Whether a held key does it again and again. Something dangerous never, whatever the plugin says. */
export const repeatsHeld = ({
  repeats,
  confirm,
  style,
}: Partial<Pick<ScreenElementOf<"button">, "repeats" | "confirm" | "style">>): boolean =>
  repeats === true && confirm === undefined && style !== "danger";

/** The first one with the shortcut; a button whose panel is open steps back for what is in it. */
function withShortcut(screen: ScreenDescription, ids: Iterable<string>, name: string): string | undefined {
  let opened: string | undefined;
  for (const id of ids) {
    const element = screen.elements.get(id);
    if (element === undefined || !("shortcut" in element) || element.shortcut !== name) continue;
    if (element.type !== "button" || element.open !== true) return id;
    opened ??= id;
  }
  return opened;
}
