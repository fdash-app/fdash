import type { KeyInput } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { waitingAfter } from "./early-key.ts";

const press = (key: string, held: Partial<KeyInput> = {}): KeyInput => ({
  ...{ key, code: `Key${key.toUpperCase()}` },
  ...{ ctrlKey: false, altKey: false, shiftKey: false, metaKey: false },
  ...held,
});
const FIND = press("f", { ctrlKey: true });
const WRAP = press("z", { altKey: true });
const NEXT = press("n");

describe("what waits for the first drawing after one more press", () => {
  it("is the last shortcut", () => {
    expect(waitingAfter(undefined, FIND, true)).toBe(FIND);
    expect(waitingAfter(FIND, WRAP, true)).toBe(WRAP);
    expect(waitingAfter(NEXT, FIND, true)).toBe(FIND);
    const back = press("b");
    expect(waitingAfter(NEXT, back, true)).toBe(back);
  });

  it("is nothing after another key", () => {
    for (const key of ["Escape", "ArrowDown", "F3"])
      expect(waitingAfter(FIND, press(key), false)).toBeUndefined();
    expect(waitingAfter(FIND, press("k", { ctrlKey: true }), false)).toBeUndefined();
    expect(waitingAfter(FIND, press("Enter", { ctrlKey: true }), false)).toBeUndefined();
    expect(waitingAfter(NEXT, press("Enter"), false)).toBeUndefined();
    expect(waitingAfter(NEXT, press("x"), false)).toBeUndefined();
  });

  it("stays with text for the field that it opens, also where a letter is a shortcut itself", () => {
    const at = press("@", { ctrlKey: true, altKey: true });
    for (const text of [press("o"), press("O", { shiftKey: true }), at, press("Dead")])
      expect(waitingAfter(FIND, text, false)).toBe(FIND);
    expect(waitingAfter(FIND, NEXT, true)).toBe(FIND);
  });

  it("stays with what a field takes with its text, also where Shift+Enter is a shortcut", () => {
    expect(waitingAfter(FIND, press("Enter"), false)).toBe(FIND);
    expect(waitingAfter(FIND, press("Backspace"), false)).toBe(FIND);
    expect(waitingAfter(FIND, press("Enter", { shiftKey: true }), true)).toBe(FIND);
  });

  it("stays while a key is only held with others", () => {
    expect(waitingAfter(FIND, press("Shift", { shiftKey: true }), false)).toBe(FIND);
  });
});
