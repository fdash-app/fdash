import { isCharacterChord, type KeyInput } from "@fdash-app/contracts";

/**
 * Key chords (brief 11.4): matched on the letter a key types, else on its place (`chordCode`), written in canonical
 * form, modifiers in the order Ctrl, Alt, Shift, Meta, then the key (`Alt+F5`, `Ctrl+Shift+K`), so
 * equal chords are equal strings (the same form as `KeyChordSchema` in plugin manifests). What a press is stands in
 * contracts, as the pages of plugins ask it too; here is what the keymap adds.
 */
export {
  bindingsOf,
  characterOf,
  chordOf,
  isCharacterChord,
  type KeyInput,
  keyName,
} from "@fdash-app/contracts";

/** The keys a browser moves the focus with: a command has them only where it can run. */
export const FOCUS_CHORDS: ReadonlySet<string> = new Set(["Tab", "Shift+Tab"]);

const ORDER = ["Ctrl", "Alt", "Shift", "Meta"] as const;

/** Key names a chord may end with: `keyName` of the `KeyboardEvent.code` values of a keyboard. */
const NAMED_KEYS = new Set([
  ..."ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789",
  ...Array.from({ length: 24 }, (_, index) => `F${index + 1}`),
  ...[
    "Escape",
    "Tab",
    "Enter",
    "Space",
    "Backspace",
    "Delete",
    "Insert",
    "Home",
    "End",
    "PageUp",
    "PageDown",
  ],
  ...["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "ContextMenu", "Pause", "PrintScreen", "ScrollLock"],
  ...["Minus", "Equal", "BracketLeft", "BracketRight", "Backslash", "Semicolon", "Quote", "Backquote"],
  ...["Comma", "Period", "Slash", "IntlBackslash", "IntlRo", "IntlYen"],
  ...["NumpadAdd", "NumpadSubtract", "NumpadMultiply", "NumpadDivide", "NumpadDecimal", "NumpadEnter"],
  ...Array.from({ length: 10 }, (_, index) => `Numpad${index}`),
]);

/**
 * Brings a chord written by a person (`shift+ctrl+a`) into canonical form (`Ctrl+Shift+A`); `null`
 * when it is not a chord (no key, a repeated modifier). A character binding (`*`) stays as it is.
 */
export function canonicalChord(text: string): string | null {
  if (isCharacterChord(text)) return text;
  const parts = text.split("+").map((part) => part.trim());
  const key = parts.pop();
  if (key === undefined || key === "") return null;
  const modifiers = new Set<string>();
  for (const part of parts) {
    const modifier = ORDER.find((name) => name.toLowerCase() === part.toLowerCase());
    if (modifier === undefined || modifiers.has(modifier)) return null;
    modifiers.add(modifier);
  }
  const normalisedKey = key.length === 1 ? key.toUpperCase() : key;
  // An unknown key name would never match a key press; refusing it lets settings report it.
  if (!NAMED_KEYS.has(normalisedKey)) return null;
  return [...ORDER.filter((name) => modifiers.has(name)), normalisedKey].join("+");
}

/** Letters, digits, signs and Space by their places, on the keypad too. */
const TYPING_KEY =
  /^(?:Shift\+)?(?:[A-Z0-9]|Space|Minus|Equal|Bracket(?:Left|Right)|Backslash|Semicolon|Quote|Backquote|Comma|Period|Slash|Intl\w+|Numpad(?!Enter)\w+)$/;

/** Whether a canonical chord is, on some keyboard, how one types a character: a key alone or with Shift, or the character itself. */
export function typesCharacter(chord: string): boolean {
  return isCharacterChord(chord) || TYPING_KEY.test(chord);
}

/**
 * Whether a press types text (type to filter in a file list): a printable character without Ctrl,
 * Alt or Meta. Shift is allowed (capitals).
 */
export function isTypingKey(input: KeyInput): boolean {
  return (
    !input.ctrlKey && !input.altKey && !input.metaKey && [...input.key].length === 1 && input.key !== " "
  );
}
