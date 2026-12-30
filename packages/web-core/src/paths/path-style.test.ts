import type { WindowsPathsDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { pathStyle, TEXT_FORM_STYLE } from "./path-style.ts";

const windows = pathStyle({ drives: [{ letter: "C", rootId: "c" }] } satisfies WindowsPathsDto);
const at = (rootId: string, ...segments: string[]) => ({ rootId, segments });

describe("the style of a core that runs on Windows", () => {
  it("writes a drive's paths as Explorer does, others with backslashes", () => {
    expect(windows.text(at("c"))).toBe("C:\\");
    expect(windows.text(at("c", "Users", "100%.txt"))).toBe("C:\\Users\\100%.txt");
    expect(windows.text(at("home", "docs"))).toBe("\\home\\docs");
    expect(windows.text(null)).toBe("\\");
    expect(windows.separator).toBe("\\");
  });

  it("does not write a name that ends in white space as a drive path, which would be trimmed", () => {
    expect(windows.text(at("c", "a "))).toBe("\\c\\a ");
  });

  it("names a path in a message by the drive, else by its folders", () => {
    expect(windows.label(at("c", "a", "b.txt"), ["C:", "a", "b.txt"])).toBe("C:\\a\\b.txt");
    expect(windows.label(at("home", "b.txt"), ["Home", "b.txt"])).toBe("Home \\ b.txt");
  });
});

describe("the style of a core that says nothing", () => {
  it("is the text form", () => {
    const style = pathStyle(undefined);
    expect(style).toBe(TEXT_FORM_STYLE);
    expect(style.text(at("c", "a%b"))).toBe("/c/a%25b");
    expect(style.text(null)).toBe("/");
    expect(style.label(at("c", "a"), ["C:", "a"])).toBe("C: / a");
  });
});

describe("a path the core names as text", () => {
  it("is shown as Windows writes it where nothing in it is escaped or mounted", () => {
    const windows = pathStyle({ drives: [{ letter: "C", rootId: "c" }] });
    expect(windows.ofTextForm("/c/a/b.txt")).toBe("C:\\a\\b.txt");
    expect(windows.ofTextForm("/c/100%25.txt")).toBe("\\c\\100%25.txt");
    expect(windows.ofTextForm("/home/docs")).toBe("\\home\\docs");
    expect(TEXT_FORM_STYLE.ofTextForm("/c/a")).toBe("/c/a");
  });
});
