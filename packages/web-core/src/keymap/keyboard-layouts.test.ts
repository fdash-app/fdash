import { describe, expect, it } from "vitest";
import { chordOf, type KeyInput } from "./chord.ts";
import { keyPressAction } from "./key-press.ts";
import { buildKeymap } from "./keymap.ts";
import { editedChords, recordKey, startRecording, startShortcutEditor } from "./shortcut-editor.ts";

type Modifiers = Partial<Pick<KeyInput, "ctrlKey" | "altKey" | "shiftKey" | "metaKey">>;
const CTRL = { ctrlKey: true };
const ALT = { altKey: true };
const SHIFT = { shiftKey: true };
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

  it.each<[string, string, string, Modifiers, string]>([
    ["US", "Digit0", "0", {}, "0"],
    ["US, Shift", "Digit1", "!", SHIFT, "Shift+1"],
    ["US, Shift", "Digit1", "!", { ...CTRL, ...SHIFT }, "Ctrl+Shift+1"],
    ["Czech, by its place", "Digit0", "é", {}, "0"],
    ["Czech", "Digit0", "0", SHIFT, "0"],
    ["Czech", "Digit3", "š", ALT, "Alt+3"],
    ["Czech", "Digit3", "3", { ...ALT, ...SHIFT }, "Alt+3"],
    ["AZERTY, by its place", "Digit0", "à", {}, "0"],
    ["AZERTY", "Digit0", "0", SHIFT, "0"],
    ["AZERTY, Caps Lock", "Digit0", "0", {}, "0"],
    ["a digit at another place", "Digit5", "7", SHIFT, "7"],
    ["keypad", "Numpad0", "0", {}, "Numpad0"],
    ["keypad without Num Lock", "Numpad0", "Insert", {}, "Insert"],
    ["keypad without Num Lock, a key without a name", "Numpad5", "Clear", {}, "Numpad5"],
    ["no scan code", "", "3", SHIFT, "3"],
  ])("%s: the digit key %s types %s", (_layout, code, key, modifiers, chord) => {
    expect(chordOf(press(code, key, modifiers))).toBe(chord);
  });

  it("leaves signs and named keys at their place", () => {
    expect(chordOf(press("Comma", ";", ALT))).toBe("Alt+Comma");
    expect(chordOf(press("Semicolon", "ů", CTRL))).toBe("Ctrl+Semicolon");
    expect(chordOf(press("F5", "F5"))).toBe("F5");
    expect(chordOf(press("Numpad1", "1"))).toBe("Numpad1");
    expect(chordOf(press("NumpadDecimal", ","))).toBe("NumpadDecimal");
    // Without Num Lock.
    expect(chordOf(press("Numpad1", "End"))).toBe("End");
    expect(chordOf(press("NumpadDecimal", "Delete", SHIFT))).toBe("Shift+Delete");
  });
});

it("runs the command of the letter on the key, and records the same", () => {
  const defaults = { "test.run": ["Ctrl+Z"] };
  const run = (input: KeyInput) =>
    keyPressAction(
      {
        ...input,
        altWrites: false,
        isComposing: false,
        isHeld: false,
        defaultPrevented: false,
        focus: "list",
      },
      buildKeymap(defaults),
    );
  expect(run(press("KeyY", "z", CTRL))).toEqual({ kind: "command", commandId: "test.run" });
  expect(run(press("KeyZ", "y", CTRL))).toEqual({ kind: "ignore" });
  const recording = startRecording(startShortcutEditor({ "a.b": [] }), "a.b");
  expect(editedChords(recordKey(recording, press("KeyY", "z", ALT)), "a.b")).toEqual(["Alt+Z"]);
  expect(editedChords(recordKey(recording, press("Digit1", "1", { ...ALT, ...SHIFT })), "a.b")).toEqual([
    "Alt+1",
  ]);
});

describe("a digit key that types a sign without Shift", () => {
  const run = (keymap: Record<string, string[]>, input: KeyInput, focus: "list" | "panel" = "list") =>
    keyPressAction(
      { ...input, altWrites: false, isComposing: false, isHeld: false, defaultPrevented: false, focus },
      buildKeymap(keymap),
    );
  const command = (commandId: string) => ({ kind: "command", commandId });
  const both = { "test.digit": ["1"], "test.sign": ["+"] };

  it("runs what has the sign, else what has the digit", () => {
    expect(run(both, press("Digit1", "+"))).toEqual(command("test.sign"));
    expect(run(both, press("Digit1", "1", SHIFT))).toEqual(command("test.digit"));
    expect(run({ "test.digit": ["1"] }, press("Digit1", "+"))).toEqual(command("test.digit"));
    expect(run({ "test.digit": ["2"] }, press("Digit2", "ě"))).toEqual(command("test.digit"));
    expect(run({}, press("Digit1", "+"))).toEqual({ kind: "type", text: "+" });
    // French.
    expect(run({ "test.digit": ["6"], "test.sign": ["-"] }, press("Digit6", "-"))).toEqual(
      command("test.sign"),
    );
  });

  it("leaves a US keyboard as it is, where Shift belongs to the chord", () => {
    const keymap = { "test.digit": ["Shift+5"], "test.sign": ["%"] };
    expect(run(keymap, press("Digit5", "%", SHIFT))).toEqual(command("test.digit"));
  });

  it.each<[string, KeyInput, string]>([
    ["the sign", press("Digit1", "+"), "+"],
    ["the digit with Shift", press("Digit1", "1", SHIFT), "1"],
    ["the digit for a letter", press("Digit2", "ě"), "2"],
    ["the digit with Alt", press("Digit1", "+", ALT), "Alt+1"],
    ["the French sign", press("Digit6", "-"), "-"],
    ["the US chord", press("Digit5", "%", SHIFT), "Shift+5"],
  ])("records %s, and the same press runs it, also in the jobs panel", (_what, input, chord) => {
    const recorded = recordKey(startRecording(startShortcutEditor({ "job.test": [] }), "job.test"), input);
    expect(editedChords(recorded, "job.test")).toEqual([chord]);
    const keymap = { "job.test": [chord] };
    expect(run(keymap, input)).toEqual(command("job.test"));
    expect(run(keymap, input, "panel")).toEqual(command("job.test"));
  });
});
