import { describe, expect, it } from "vitest";
import { HELD_KEY_GAP_MS, heldKeyTracker } from "./held-enter.ts";

describe("the tracker of held keys", () => {
  it("takes a repeat of Enter after a pause as a new press, as a macro key sends it", () => {
    const isHeld = heldKeyTracker();
    const enter = (repeat: boolean, timeStamp: number) => isHeld({ key: "Enter", repeat, timeStamp });
    expect(enter(false, 0)).toBe(false);
    expect(enter(true, HELD_KEY_GAP_MS)).toBe(true);
    expect(enter(true, 3 * HELD_KEY_GAP_MS)).toBe(false);
  });

  it("takes the browser's word for another key, which also ends the repeats of Enter", () => {
    const isHeld = heldKeyTracker();
    expect(isHeld({ key: "Enter", repeat: false, timeStamp: 0 })).toBe(false);
    expect(isHeld({ key: "o", repeat: true, timeStamp: 1 })).toBe(true);
    expect(isHeld({ key: "Enter", repeat: true, timeStamp: 2 })).toBe(false);
  });
});
