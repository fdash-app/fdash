import { bindingsOf, chordOf, type KeyInput } from "./chord-code.ts";
import { OWN_SHORTCUTS } from "./shortcuts.ts";

/**
 * Which shortcut a press is for: the one rule of the screens that fdash draws (web-core) and of the pages of plugins (the SDK's page
 * code), so that a key does the same in both.
 */

/** The keys of fdash's own shortcuts, first the one that shows. On a Mac Cmd does what Ctrl does. */
const OWN_KEYS: Readonly<Record<(typeof OWN_SHORTCUTS)[number], readonly string[]>> = {
  undo: ["Ctrl+Z"],
  redo: ["Ctrl+Y", "Ctrl+Shift+Z"],
  done: ["Ctrl+Enter", "Ctrl+NumpadEnter"],
};

/** The keys of one of fdash's own shortcuts; `undefined` for any other name. */
export function ownShortcutKeys(name: string): readonly string[] | undefined {
  const own = OWN_SHORTCUTS.find((each) => each === name);
  return own === undefined ? undefined : OWN_KEYS[own];
}

/** What one types or chooses in, as a CSS selector: with the focus there a press may be the field's. */
export const TYPING_FIELDS =
  "input:not([type=checkbox]), textarea, select, [contenteditable]:not([contenteditable=false])";

/** What walks by letters and arrows itself while it is open: no press in it is for a shortcut. */
export const OPEN_MENUS = "[role=menu], [role=listbox]";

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
 * The names of the shortcuts that a press may be for, of which the first that is there to use counts: the plugin's by the keys they have
 * now (`nameOf`, for a chord or a character), then one of fdash's own. So a shortcut that is not there now does not hide `done`.
 * `isTyping`: the focus is in a field, which keeps what it needs.
 */
export function pressedShortcuts(
  press: KeyInput,
  isTyping: boolean,
  nameOf: (chord: string) => string | undefined,
): readonly string[] {
  const bindings = bindingsOf(press);
  const [first] = bindings;
  if (first === undefined || (isTyping && isOfField(press, first))) return [];
  // Field by field: an event of the browser has nothing to spread.
  const { code, key, ctrlKey, altKey, shiftKey, metaKey } = press;
  const own = chordOf({ code, key, ctrlKey: ctrlKey || metaKey, altKey, shiftKey, metaKey: false }) ?? "";
  const names = [...bindings.map(nameOf), OWN_SHORTCUTS.find((each) => OWN_KEYS[each].includes(own))];
  return [...new Set(names.filter((name) => name !== undefined))];
}
