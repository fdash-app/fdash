import { describe, expect, it } from "vitest";
import { missingTags, movingTags, orderProblem } from "./release-plan.ts";
import { parseReleaseTag } from "./release-tag.ts";

const TAGS = ["m5-done", "v0.13.1", "v0.14.0", "v0.14.1", "desktop-v0.4.0", "desktop-v0.5.0"];
const RELEASED = { server: "0.14.1", desktop: "0.5.0" };

describe("the versions to release", () => {
  it.each([
    ["nothing without a new version", RELEASED, []],
    ["the server line", { ...RELEASED, server: "0.15.0" }, ["v0.15.0"]],
    ["the desktop line", { ...RELEASED, desktop: "0.5.1" }, ["desktop-v0.5.1"]],
    ["both lines", { server: "0.15.0", desktop: "0.6.0" }, ["v0.15.0", "desktop-v0.6.0"]],
  ])("is %s", (_, versions, expected) => {
    expect(missingTags(versions, TAGS)).toEqual(expected);
  });

  it("does not take the version of one line for that of the other", () => {
    expect(missingTags({ server: "0.5.0", desktop: "0.14.1" }, TAGS)).toEqual(["v0.5.0", "desktop-v0.14.1"]);
  });
});

describe("the order of the versions of a line", () => {
  const problem = (tag: string) => {
    const release = parseReleaseTag(tag);
    if (release === undefined) throw new Error(tag);
    return orderProblem(release, TAGS);
  };

  it.each(["v0.14.2", "v0.15.0", "desktop-v0.5.1"])("lets %s follow", (tag) => {
    expect(problem(tag)).toBeUndefined();
  });

  it.each([
    ["v0.13.2", "v0.14.0"],
    ["v0.14.1", "v0.14.1"],
    ["desktop-v0.4.1", "desktop-v0.5.0"],
  ])("refuses %s after %s", (tag, newer) => {
    expect(problem(tag)).toContain(`${tag} would come after ${newer}`);
  });
});

describe("the moving tags of the image", () => {
  it.each([
    ["0.15.0", ["0.15", "latest"]],
    // Its own tag may be there already, when the job runs again.
    ["0.14.1", ["0.14", "latest"]],
    ["0.13.1", ["0.13"]],
    ["0.14.0", []],
  ])("are for %s %j", (version, expected) => {
    expect(movingTags(version, TAGS)).toEqual(expected);
  });

  it("do not wait for the desktop line, and a beta has none", () => {
    expect(movingTags("0.14.1", [...TAGS, "desktop-v0.20.0"])).toEqual(["0.14", "latest"]);
    expect(() => movingTags("0.15.0-beta.1", TAGS)).toThrow("no released version");
  });
});
