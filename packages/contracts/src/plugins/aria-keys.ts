/** Keys that a chord names by their place on a US keyboard, by the character they type there. */
const TYPED: Readonly<Record<string, string>> = {
  Minus: "-",
  Equal: "=",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  IntlBackslash: "\\",
  IntlRo: "\\",
  IntlYen: "¥",
  Semicolon: ";",
  Quote: "'",
  Backquote: "`",
  Comma: ",",
  Period: ".",
  Slash: "/",
  NumpadAdd: "Plus",
  NumpadSubtract: "-",
  NumpadMultiply: "*",
  NumpadDivide: "/",
  NumpadDecimal: ".",
  NumpadEnter: "Enter",
};

function ariaKey(chord: string): string {
  // The plus sign alone is a key; ARIA has a word for it, as it stands between the others.
  if (chord === "+") return "Plus";
  const parts = chord.split("+");
  const key = parts.pop() ?? "";
  const modifiers = parts.map((name) => (name === "Ctrl" ? "Control" : name));
  return [...modifiers, TYPED[key] ?? key.replace(/^Numpad(?=\d$)/, "")].join("+");
}

/**
 * The value of `aria-keyshortcuts` for key chords as fdash writes them (`Ctrl+BracketLeft`): ARIA wants the names of
 * `KeyboardEvent.key` (`Control+[`). `undefined` when there is none. For the pages of plugins; the same as `ariaKeys` of ui-kit, which
 * imports nothing of fdash (`aria-keys.test.ts` in apps/web holds both together).
 */
export function ariaKeys(chords: readonly string[]): string | undefined {
  const keys = new Set(chords.filter((chord) => chord !== "").map(ariaKey));
  return keys.size === 0 ? undefined : [...keys].join(" ");
}
