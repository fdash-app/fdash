import { describe, expect, it } from "vitest";
import { comingVersion, highest, type Level, levelOf, raised } from "./coming-version.ts";
import { compareVersions, parseVersion } from "./release-tag.ts";

const version = (text: string) => {
  const parsed = parseVersion(text);
  if (parsed === undefined) throw new Error(text);
  return parsed;
};
const coming = (released: string, now: string, level: Level) =>
  comingVersion(version(released), version(now), level).text;

describe("the level of a change", () => {
  it("is the highest one of its groups", () => {
    expect(levelOf([])).toBe("patch");
    expect(levelOf(["Fixed"])).toBe("patch");
    expect(levelOf(["Changed", "Fixed"])).toBe("minor");
    expect(levelOf(["Added"])).toBe("minor");
    expect(levelOf(["Breaking changes", "Fixed"])).toBe("major");
    expect(levelOf(["Removed"])).toBe("major");
    expect(highest("patch", "major", "minor")).toBe("major");
    expect(highest()).toBe("patch");
  });

  it.each<[string, Level, string]>([
    ["0.14.1", "patch", "0.14.2"],
    ["0.14.1", "minor", "0.15.0"],
    ["0.14.1", "major", "0.15.0"],
    ["1.4.1", "patch", "1.4.2"],
    ["1.4.1", "minor", "1.5.0"],
    ["1.4.1", "major", "2.0.0"],
  ])("raises %s by a %s to %s", (from, level, to) => {
    expect(raised(version(from), level).text).toBe(to);
  });
});

describe("the coming version", () => {
  it("is the released one raised once, however many changes come", () => {
    expect(coming("0.14.1", "0.14.1", "patch")).toBe("0.14.2");
    expect(coming("0.14.1", "0.14.2", "patch")).toBe("0.14.2");
    expect(coming("0.14.1", "0.14.2", "minor")).toBe("0.15.0");
    expect(coming("0.14.1", "0.15.0", "minor")).toBe("0.15.0");
    expect(coming("1.4.1", "1.5.0", "major")).toBe("2.0.0");
  });

  it("does not go back when the line that raised it is gone", () => {
    expect(coming("0.14.1", "0.15.0", "patch")).toBe("0.15.0");
  });

  it("is never one that was raised twice, or by nobody's rule", () => {
    for (const now of ["0.16.0", "0.14.3", "0.15.1", "0.13.0", "2.0.0", "0.15.0-rc.1"])
      expect(coming("0.14.1", now, "minor")).toBe("0.15.0");
  });

  it("is 1.0.0 only when somebody wrote it", () => {
    expect(coming("0.14.1", "0.15.0", "major")).toBe("0.15.0");
    expect(coming("0.14.1", "1.0.0", "major")).toBe("1.0.0");
  });
});

it("orders betas between the releases, by their number and not by its text", () => {
  const ordered = ["0.14.1", "0.15.0-beta.5", "0.15.0-beta.12", "0.15.0"].map(version);
  expect(ordered.toReversed().toSorted(compareVersions)).toEqual(ordered);
});
