import { ariaKeys as inPages } from "@fdash-app/contracts";
import { ariaKeys } from "@fdash-app/ui-kit";
import { expect, it } from "vitest";

/** Every key name that a chord may end with and that is not its own name in ARIA, and some that are. */
const KEYS = [
  ..."AZ09+*",
  ...["Minus", "Equal", "BracketLeft", "BracketRight", "Backslash", "Semicolon", "Quote", "Backquote"],
  ...["Comma", "Period", "Slash", "IntlBackslash", "IntlRo", "IntlYen"],
  ...["NumpadAdd", "NumpadSubtract", "NumpadMultiply", "NumpadDivide", "NumpadDecimal", "NumpadEnter"],
  ...Array.from({ length: 10 }, (_, index) => `Numpad${index}`),
  ...["F8", "Escape", "Space", "ArrowUp", "PageDown", "Ctrl+F", "Ctrl+Alt+Shift+Meta+BracketLeft"],
];

it("names a key for screen readers in the pages of plugins as in fdash", () => {
  for (const key of KEYS) expect(inPages([key])).toBe(ariaKeys([key]));
  expect(inPages(KEYS)).toBe(ariaKeys(KEYS));
  expect(inPages([])).toBe(ariaKeys([]));
});
