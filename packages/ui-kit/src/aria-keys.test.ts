import { expect, it } from "vitest";
import { ariaKeys } from "./aria-keys.ts";

it("names keys as ARIA does", () => {
  const names = {
    F8: "F8",
    N: "N",
    "Ctrl+F": "Control+F",
    "Ctrl+Alt+Shift+Meta+K": "Control+Alt+Shift+Meta+K",
    "Alt+Shift+Period": "Alt+Shift+.",
    "Ctrl+BracketLeft": "Control+[",
    "Ctrl+Numpad0": "Control+0",
    NumpadAdd: "Plus",
    "+": "Plus",
    "*": "*",
    "Alt+ArrowUp": "Alt+ArrowUp",
    Space: "Space",
  };
  for (const [chord, name] of Object.entries(names)) expect(ariaKeys([chord])).toBe(name);
});

it("says each key once, and nothing without keys", () => {
  expect(ariaKeys(["+", "Equal", "NumpadAdd"])).toBe("Plus =");
  expect(ariaKeys(["Ctrl+Enter", "Ctrl+NumpadEnter"])).toBe("Control+Enter");
  expect(ariaKeys([])).toBeUndefined();
  expect(ariaKeys([""])).toBeUndefined();
});
