import { describe, expect, it } from "vitest";
import { lengthPx } from "./css-length.ts";

describe("lengthPx", () => {
  it("computes what theme.css writes", () => {
    const tokens = { "--a": "14px", "--b": "calc(var(--a) * 1.5)" };
    expect(lengthPx("22px", {})).toBe(22);
    expect(lengthPx("max(22px, round(up, 1.5 * var(--a) + 3px, 2px))", tokens)).toBe(24);
    expect(lengthPx("calc((var(--b) - 1px) / 2)", tokens)).toBe(10);
  });

  it("refuses what it does not know instead of guessing", () => {
    expect(() => lengthPx("var(--none)", {})).toThrow("no token --none");
    for (const text of ["2rem", "auto", "min(1px, 2px)", "1px 2px", "round(down, 3px, 2px)", "calc(1px"]) {
      expect(() => lengthPx(text, {}), text).toThrow();
    }
  });
});
