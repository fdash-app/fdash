const NAMED_KEY =
  /^(?:F(?:[1-9]|1\d|2[0-4])|Escape|Tab|Enter|Backspace|Delete|Insert|Home|End|Page(?:Up|Down)|Arrow(?:Up|Down|Left|Right)|ContextMenu|Pause|PrintScreen|ScrollLock)$/;

/**
 * The key of a press that a key chord is matched on (brief 11.4), as the `code` it has on a US keyboard. A key that types
 * a letter from A to Z is that letter's, wherever the layout has it: Ctrl+Z is the key labelled Z also on a German or
 * French keyboard. A key that types a digit is that digit's in the same way, but for the keypad, whose keys are keys of
 * their own; without Num Lock they are the keys that they then are (End, Delete, an arrow). Every other press is matched by the place of its key, its `code`: signs, named keys, a digit key that types
 * something else (Czech and French ones do without Shift), and a letter key that types no Latin letter (Cyrillic, AltGr,
 * Option on a Mac, a dead key). A press injected without a scan code (macro keys, remote desktops) has an empty `code` and
 * only a `key`; for it, the code a US keyboard has for that key, "" when there is none (a modifier, a symbol). The one place
 * that decides it, for the app and the plugin SDK, so a plugin page passes on the same keys the app takes.
 */
export function chordCode(press: { readonly code: string; readonly key: string }): string {
  const { code, key } = press;
  if (/^[A-Za-z]$/.test(key)) return `Key${key.toUpperCase()}`;
  if (typesDigit(press)) return `Digit${key}`;
  if (KEYPAD_KEY.test(code) && NAMED_KEY.test(key)) return key;
  if (code !== "") return code;
  if (key === " ") return "Space";
  return NAMED_KEY.test(key) ? key : "";
}

/** A key of the keypad that Num Lock changes. */
const KEYPAD_KEY = /^Numpad(?:\d|Decimal)$/;

const typesDigit = ({ code, key }: { readonly code: string; readonly key: string }) =>
  /^[0-9]$/.test(key) && !code.startsWith("Numpad");

/**
 * Whether Shift belongs to the chord of a press. Not where the key types a digit with it: on a Czech or French keyboard that is how one types
 * it, and on a US one Shift and a digit key type a sign.
 */
export const chordShift = (press: Pick<KeyInput, "code" | "key" | "shiftKey">): boolean =>
  press.shiftKey && !typesDigit(press);

/** What a chord is built from; a DOM `KeyboardEvent` has these fields. */
export interface KeyInput {
  readonly code: string;
  readonly key: string;
  readonly ctrlKey: boolean;
  readonly altKey: boolean;
  readonly shiftKey: boolean;
  readonly metaKey: boolean;
}

const MODIFIER_CODE = /^(?:Control|Alt|Shift|Meta|OS)(?:Left|Right)$/;

/** The key part of a chord: `KeyA` is `A`, `Digit1` is `1`; every other code stays as it is. */
export function keyName(code: string): string {
  return /^(?:Key[A-Z]|Digit[0-9])$/.test(code) ? code.slice(-1) : code;
}

/** The canonical chord of a key press (`KeyChordSchema`); `null` for a modifier pressed alone or an unknown key. */
export function chordOf(press: KeyInput): string | null {
  const code = chordCode(press);
  if (code === "" || MODIFIER_CODE.test(code)) return null;
  const parts: string[] = [];
  if (press.ctrlKey) parts.push("Ctrl");
  if (press.altKey) parts.push("Alt");
  if (chordShift(press)) parts.push("Shift");
  if (press.metaKey) parts.push("Meta");
  parts.push(keyName(code));
  return parts.join("+");
}

/**
 * Whether a binding is a character rather than a key chord (owner decision 2026-12-21, `*` inverts
 * the selection): one printable character that is not a letter, digit or space, matched on the
 * character a key press types (`KeyboardEvent.key`) without Ctrl, Alt or Meta, so `*` works from
 * Shift+8 on a US keyboard, from the numpad and from any layout that has it somewhere else.
 */
export function isCharacterChord(text: string): boolean {
  return [...text].length === 1 && /^[^\p{L}\p{N}\p{M}\s]$/u.test(text);
}

/** The character binding a key press types (`isCharacterChord`), or `null`. */
export function characterOf(press: KeyInput): string | null {
  if (press.ctrlKey || press.altKey || press.metaKey) return null;
  return isCharacterChord(press.key) ? press.key : null;
}

/**
 * What a press may be bound as, the first that is bound counts: its chord, then the character it types. A digit key that types a sign
 * without Shift is that sign first, as on a Czech keyboard (`+` on the key of 1), and its digit only where nothing has the sign. Recorded
 * is the first, so that the same press runs it. The Enter of the keypad is Enter where nothing has `NumpadEnter` itself.
 */
export function bindingsOf(press: KeyInput): readonly string[] {
  const chord = chordOf(press);
  const character = characterOf(press);
  const found = /^[0-9]$/.test(chord ?? "") ? [character, chord] : [chord, character];
  if (press.code === "NumpadEnter" && chord !== null) found.push(chord.replace("NumpadEnter", "Enter"));
  return found.filter((binding) => binding !== null);
}
