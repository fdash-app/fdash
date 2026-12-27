import { describe, expect, it } from "vitest";
import { looksBinary } from "./shown-text.ts";

describe("looksBinary", () => {
  it("takes one control character in a hundred bytes, and no more", () => {
    const withControls = (count: number) => new Uint8Array(1000).fill(0x61).fill(0x01, 0, count);
    expect(looksBinary(withControls(10))).toBe(false);
    expect(looksBinary(withControls(11))).toBe(true);
  });
});
