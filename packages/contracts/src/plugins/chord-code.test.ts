import { describe, expect, it } from "vitest";
import { chordCode } from "./chord-code.ts";

describe("the key of a press that a chord is matched on", () => {
  it("is the letter it types, wherever the layout has it", () => {
    expect(chordCode({ code: "KeyY", key: "z" })).toBe("KeyZ");
    expect(chordCode({ code: "KeyZ", key: "Y" })).toBe("KeyY");
    expect(chordCode({ code: "Semicolon", key: "m" })).toBe("KeyM");
  });

  it("is its code where it types no Latin letter", () => {
    for (const key of ["я", "ω", "Ω", "€", "Dead", "Process", ""]) {
      expect(chordCode({ code: "KeyZ", key }), key).toBe("KeyZ");
    }
    expect(chordCode({ code: "Digit2", key: "ě" })).toBe("Digit2");
    expect(chordCode({ code: "NumpadEnter", key: "Enter" })).toBe("NumpadEnter");
    expect(chordCode({ code: "ShiftLeft", key: "Shift" })).toBe("ShiftLeft");
  });

  it("is the digit it types, but on the keypad", () => {
    expect(chordCode({ code: "Digit1", key: "1" })).toBe("Digit1");
    expect(chordCode({ code: "Digit5", key: "7" })).toBe("Digit7");
    expect(chordCode({ code: "Numpad7", key: "7" })).toBe("Numpad7");
  });

  it("comes from the key of a press without a code", () => {
    const of = (key: string) => chordCode({ code: "", key });
    const named = [
      "Enter",
      "Escape",
      "Tab",
      "Delete",
      "PageUp",
      "ArrowLeft",
      "ContextMenu",
      "F1",
      "F19",
      "F24",
    ];
    for (const key of named) expect(of(key)).toBe(key);
    expect(of(" ")).toBe("Space");
    expect(of("a")).toBe("KeyA");
    expect(of("A")).toBe("KeyA");
    expect(of("7")).toBe("Digit7");
  });

  it("is unknown for modifiers, symbols and everything else without a code", () => {
    for (const key of ["", "Shift", "Control", "Alt", "Meta", "ě", "*", "Dead", "Process", "F0", "F25"]) {
      expect(chordCode({ code: "", key }), key).toBe("");
    }
  });
});
