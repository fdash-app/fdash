import { describe, expect, it } from "vitest";
import { chordOf, type KeyInput } from "./chord.ts";
import { keyPressAction } from "./key-press.ts";
import { buildKeymap } from "./keymap.ts";
import { editedChords, recordKey, startRecording, startShortcutEditor } from "./shortcut-editor.ts";

type Modifiers = Partial<Pick<KeyInput, "ctrlKey" | "altKey" | "shiftKey" | "metaKey">>;
const CTRL = { ctrlKey: true };
const ALT = { altKey: true };
/** AltGr as Windows sends it. */
const ALT_GR = { ctrlKey: true, altKey: true };

/** A press as a browser tells it: the place of the key on a US keyboard, and what it types. */
const press = (code: string, key: string, modifiers: Modifiers = {}): KeyInput => ({
  code,
  key,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  ...modifiers,
});

describe("the letter of a chord on keyboards of other layouts", () => {
  it.each<[string, string, string, Modifiers, string]>([
    ["US", "KeyZ", "z", CTRL, "Ctrl+Z"],
    ["US", "KeyY", "y", CTRL, "Ctrl+Y"],
    ["US, Shift", "KeyK", "K", { ...CTRL, shiftKey: true }, "Ctrl+Shift+K"],
    ["US, Caps Lock", "KeyZ", "Z", CTRL, "Ctrl+Z"],
    ["QWERTZ", "KeyY", "z", CTRL, "Ctrl+Z"],
    ["QWERTZ", "KeyZ", "y", CTRL, "Ctrl+Y"],
    ["QWERTZ, Shift and Caps Lock", "KeyY", "z", { ...CTRL, shiftKey: true }, "Ctrl+Shift+Z"],
    ["AZERTY", "KeyQ", "a", CTRL, "Ctrl+A"],
    ["AZERTY", "KeyA", "q", CTRL, "Ctrl+Q"],
    ["AZERTY", "KeyW", "z", CTRL, "Ctrl+Z"],
    ["AZERTY, a letter where US has a sign", "Semicolon", "M", { ...ALT, shiftKey: true }, "Alt+Shift+M"],
    ["Cyrillic", "KeyZ", "я", CTRL, "Ctrl+Z"],
    ["Cyrillic", "KeyC", "С", CTRL, "Ctrl+C"],
    ["Greek", "KeyV", "ω", CTRL, "Ctrl+V"],
  ])("%s: %s types %s", (_layout, code, key, modifiers, chord) => {
    expect(chordOf(press(code, key, modifiers))).toBe(chord);
  });

  it("is that of the place where the key types no Latin letter: AltGr, Option on a Mac and dead keys", () => {
    expect(chordOf(press("KeyE", "€", ALT_GR))).toBe("Ctrl+Alt+E");
    expect(chordOf(press("KeyT", "†", ALT))).toBe("Alt+T");
    expect(chordOf(press("KeyN", "Dead", ALT))).toBe("Alt+N");
    expect(chordOf(press("KeyE", "Unidentified", CTRL))).toBe("Ctrl+E");
  });

  it("leaves digits, signs and named keys at their place", () => {
    // Czech digits are typed with Shift.
    expect(chordOf(press("Digit3", "š", ALT))).toBe("Alt+3");
    expect(chordOf(press("Comma", ";", ALT))).toBe("Alt+Comma");
    expect(chordOf(press("Semicolon", "ů", CTRL))).toBe("Ctrl+Semicolon");
    expect(chordOf(press("F5", "F5"))).toBe("F5");
    expect(chordOf(press("Numpad1", "End"))).toBe("Numpad1");
  });
});

it("runs the command of the letter on the key, and records the same", () => {
  const defaults = { "test.run": ["Ctrl+Z"] };
  const run = (input: KeyInput) =>
    keyPressAction(
      { ...input, isComposing: false, defaultPrevented: false, focus: "list" },
      buildKeymap(defaults),
    );
  expect(run(press("KeyY", "z", CTRL))).toEqual({ kind: "command", commandId: "test.run" });
  expect(run(press("KeyZ", "y", CTRL))).toEqual({ kind: "ignore" });
  const recording = startRecording(startShortcutEditor({ "a.b": [] }), "a.b");
  expect(editedChords(recordKey(recording, press("KeyY", "z", ALT)), "a.b")).toEqual(["Alt+Z"]);
});
