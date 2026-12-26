import { describe, expect, it } from "vitest";
import { TextCache } from "./text-cache.ts";

describe("the texts kept", () => {
  it("lets those go that were asked for longest ago once there are too many characters", () => {
    const texts = new TextCache(10);
    texts.set(1, "aaaa");
    texts.set(2, "bbbb");
    expect(texts.get(1)).toBe("aaaa");
    texts.set(3, "cccc");
    expect([1, 2, 3].map((page) => texts.get(page))).toEqual(["aaaa", undefined, "cccc"]);
    // Another text of the same page takes the place of the first.
    texts.set(3, "c");
    texts.set(4, "ddddd");
    expect([1, 3, 4].map((page) => texts.get(page))).toEqual(["aaaa", "c", "ddddd"]);
  });

  it("keeps no text that is too long by itself, and lets the others go for it", () => {
    const texts = new TextCache(3);
    texts.set(1, "a");
    texts.set(2, "bbbb");
    expect([texts.get(1), texts.get(2)]).toEqual([undefined, undefined]);
    texts.set(3, "ccc");
    expect(texts.get(3)).toBe("ccc");
  });
});
