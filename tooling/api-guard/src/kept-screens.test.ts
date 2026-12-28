import { describe, expect, it } from "vitest";
import type { StoredFingerprint } from "./judge.ts";
import { keptScreens, screensProblems } from "./kept-screens.ts";
import { shapeOf } from "./shape.ts";
import { readFingerprints } from "./stored-fingerprints.ts";

const stored = (version: string, released: string | null, ...capabilities: string[]): StoredFingerprint => {
  const facts = Object.fromEntries(capabilities.map((name) => [`capability ${name}`, "offered"]));
  const shape = shapeOf({ facts, demands: {}, takes: {}, gives: {}, types: {} });
  return { folder: "0.6", fingerprint: { version, released, shape } };
};
const kept = (version: string) => `packages/contracts/api/plugin/0.6/${version}.js`;
const problems = (files: Record<string, string>, ...fingerprints: StoredFingerprint[]) =>
  screensProblems(fingerprints, Object.keys(files), (file) => Promise.resolve(files[file]));

describe("the sample screens of each released version of the plugin API", () => {
  it("are there and built for their version", async () => {
    expect(await screensProblems(await readFingerprints("plugin"), await keptScreens())).toEqual([]);
  });

  it("are needed from the first version with screens on, once it is released", async () => {
    const versions = [stored("0.6.0", "v0.9.0"), stored("0.6.1", "v0.11.0", "screens")];
    const next = stored("0.6.2", null, "screens");
    expect(await problems({ [kept("0.6.1")]: "v=`0.6.1`" }, ...versions, next)).toEqual([]);
    expect(await problems({}, ...versions, next)).toEqual([
      `${kept("0.6.1")} is missing: build it from the tag of its release.`,
    ]);
  });

  it("are those of no other version, and go with theirs", async () => {
    const files = { [kept("0.6.1")]: 'v="0.6.2"', [kept("0.5.0")]: 'v="0.5.0"' };
    expect(await problems(files, stored("0.6.1", "v0.11.0", "screens"))).toEqual([
      `${kept("0.5.0")} belongs to no released version that is supported: delete it.`,
      `${kept("0.6.1")} is not built for 0.6.1.`,
    ]);
  });
});
