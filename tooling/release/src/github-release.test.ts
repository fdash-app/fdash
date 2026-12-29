import { describe, expect, it } from "vitest";
import { filesProblem, releaseArguments, releaseState } from "./github-release.ts";
import { parseReleaseTag } from "./release-tag.ts";

const COMMIT = "2270cfdbb";
const release = (tag: string) => {
  const parsed = parseReleaseTag(tag);
  if (parsed === undefined) throw new Error(tag);
  return parsed;
};
const ref = (tag: string, sha = COMMIT) => ({ ref: `refs/tags/${tag}`, object: { sha } });
const listed = (tag_name: string, draft = false) => ({ tag_name, draft });

describe("a release on GitHub", () => {
  it("is made when there is none", () => {
    expect(releaseState("v0.9.1", COMMIT, [], [listed("v0.9.0")])).toBe("missing");
    expect(releaseState("v0.9.1", COMMIT, [ref("v0.9.10", "other")], [listed("v0.9.10")])).toBe("missing");
  });

  it("is made beside what an interrupted try left: a draft, or the tag of this commit", () => {
    expect(releaseState("v0.9.1", COMMIT, [], [listed("v0.9.1", true)])).toBe("missing");
    expect(releaseState("v0.9.1", COMMIT, [ref("v0.9.1")], [])).toBe("missing");
  });

  it("is done when it is there for this commit", () => {
    expect(releaseState("v0.9.1", COMMIT, [ref("v0.9.1")], [listed("v0.9.1")])).toBe("done");
  });

  it("is never moved to another commit", () => {
    for (const releases of [[], [listed("v0.9.1")]])
      expect(() => releaseState("v0.9.1", COMMIT, [ref("v0.9.1", "other")], releases)).toThrow(
        "v0.9.1 exists already for other",
      );
  });
});

describe("the files of a release", () => {
  const files = ["linux-x64.AppImage", "linux-x64.deb", "windows-x64.exe"].map(
    (end) => `/tmp/desktop/fdash-desktop-0.6.0-core-0.15.0-${end}`,
  );

  it("are every package of the desktop app, and none of the server", () => {
    expect(filesProblem(release("desktop-v0.6.0"), files)).toBeUndefined();
    expect(filesProblem(release("v0.15.0"), [])).toBeUndefined();
  });

  it("are refused when one is missing, too many or of another version", () => {
    const wrong = [
      [],
      files.slice(0, 2),
      [...files, ...files.slice(0, 1)],
      files.map((f) => f.replace("0.6.0", "0.6.1")),
    ];
    for (const each of wrong)
      expect(filesProblem(release("desktop-v0.6.0"), each)).toContain("needs one file each");
    expect(filesProblem(release("v0.15.0"), files)).toContain("needs no files");
  });
});

describe("the call that makes a release", () => {
  const TAGS = ["v0.14.1", "desktop-v0.5.0"];
  const made = (tag: string, files: string[] = []) =>
    releaseArguments(release(tag), COMMIT, "# Notes", TAGS, files);

  it("tags the commit of the run", () => {
    expect(made("v0.15.0")).toEqual([
      ...["release", "create", "v0.15.0", "--target", COMMIT, "--title", "fdash 0.15.0"],
      ...["--notes", "# Notes", "--latest=true"],
    ]);
  });

  it("marks the desktop app as a preview, and nothing older as the latest", () => {
    expect(made("desktop-v0.6.0", ["a.deb"]).slice(5)).toEqual([
      ...["--title", "fdash desktop 0.6.0 (preview)", "--notes", "# Notes", "--prerelease", "a.deb"],
    ]);
    expect(made("v0.13.2")).toContain("--latest=false");
  });
});
