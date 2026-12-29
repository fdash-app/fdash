import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { glibcProblem, neededGlibc, OLDEST_GLIBC } from "./glibc.ts";

/** The names in an executable. */
const names = (...all: readonly string[]) => Buffer.from(["\x7fELF", ...all, ""].join("\0"), "latin1");

describe("the glibc an executable needs", () => {
  it("is the newest it asks for, by number and not by text", () => {
    expect(neededGlibc(names("GLIBC_2.2.5", "GLIBC_2.34", "GLIBC_2.4", "open64"))).toBe("2.34");
    expect(neededGlibc(names("GLIBC_2.9", "GLIBC_2.17"))).toBe("2.17");
    expect(neededGlibc(names("GCC_4.2.0", "NOT_GLIBC_2.40"))).toBeUndefined();
  });

  it("may be as new as promised and no newer", () => {
    expect(glibcProblem("core", names("GLIBC_2.34"))).toBeUndefined();
    expect(glibcProblem("core", names("GLIBC_2.34", "GLIBC_2.38"))).toBe(
      "core needs glibc 2.38, newer than the promised 2.34",
    );
    expect(glibcProblem("core", names("GLIBC_ABI_DT_RELR"))).toContain("needs glibc 2.36");
  });

  it("is what the README promises", () => {
    const readme = readFileSync(join(import.meta.dirname, "../../../README.md"), "utf8");
    expect(/glibc (\d+\.\d+)/.exec(readme)?.[1]).toBe(OLDEST_GLIBC);
  });
});
