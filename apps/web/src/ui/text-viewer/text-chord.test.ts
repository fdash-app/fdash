import { expect, it } from "vitest";
import { textChord } from "./text-chord.ts";

const UP = { altKey: false, ctrlKey: false, metaKey: false, shiftKey: false };

it.each([
  ["z", "KeyZ", { altKey: true }, "Alt+Z"],
  // A Czech or German keyboard: Z and Y are the other way round.
  ["z", "KeyY", { altKey: true }, "Alt+Z"],
  ["y", "KeyZ", { altKey: true }, "Alt+Y"],
  // A French one.
  ["a", "KeyQ", { ctrlKey: true }, "Ctrl+A"],
  // A Mac types another character with Alt.
  ["Ω", "KeyZ", { altKey: true }, "Alt+Z"],
  ["f", "KeyF", { metaKey: true }, "Ctrl+F"],
  ["F", "KeyF", { ctrlKey: true }, "Ctrl+F"],
  ["z", "KeyZ", { altKey: true, ctrlKey: true }, "Ctrl+Alt+Z"],
  ["Z", "KeyZ", { altKey: true, shiftKey: true }, "Alt+Shift+Z"],
  ["z", "KeyZ", {}, "Z"],
  ["Home", "Home", { ctrlKey: true }, "Ctrl+Home"],
  [" ", "Space", { shiftKey: true }, "Shift+Space"],
])("calls %s on the key %s with %j %s", (key, code, held, chord) => {
  expect(textChord({ ...UP, ...held, key, code })).toBe(chord);
});

it("calls a modifier alone nothing", () => {
  expect(textChord({ ...UP, key: "Alt", code: "AltLeft", altKey: true })).toBeUndefined();
});
