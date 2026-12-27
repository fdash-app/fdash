const NAMED_KEY =
  /^(?:F(?:[1-9]|1\d|2[0-4])|Escape|Tab|Enter|Backspace|Delete|Insert|Home|End|Page(?:Up|Down)|Arrow(?:Up|Down|Left|Right)|ContextMenu|Pause|PrintScreen|ScrollLock)$/;

/**
 * The key of a press that a key chord is matched on (brief 11.4), as the `code` it has on a US keyboard. A key that types
 * a letter from A to Z is that letter's, wherever the layout has it: Ctrl+Z is the key labelled Z also on a German or
 * French keyboard. Every other press is matched by the place of its key, its `code`: digits, signs, named keys, and a
 * letter key that types no Latin letter (Cyrillic, AltGr, Option on a Mac, a dead key). A press injected without a scan
 * code (macro keys, remote desktops) has an empty `code` and only a `key`; for it, the code a US keyboard has for that
 * key, "" when there is none (a modifier, a symbol). The one place that decides it, for the app and the plugin SDK, so a
 * plugin page passes on the same keys the app takes.
 */
export function chordCode(press: { readonly code: string; readonly key: string }): string {
  const { code, key } = press;
  if (/^[A-Za-z]$/.test(key)) return `Key${key.toUpperCase()}`;
  if (code !== "") return code;
  if (key === " ") return "Space";
  if (/^[0-9]$/.test(key)) return `Digit${key}`;
  return NAMED_KEY.test(key) ? key : "";
}
