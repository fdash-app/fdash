import { expect, it } from "vitest";
import type { StoredFingerprint } from "./judge.ts";
import { newlyReleased } from "./released-with.ts";
import { shapeOf } from "./shape.ts";

const stored = (version: string, released: string | null, fact = "one"): StoredFingerprint => {
  const shape = shapeOf({ facts: { fact }, demands: {}, takes: {}, gives: {}, types: {} });
  return { folder: version.slice(0, 3), fingerprint: { version, released, shape } };
};

it("marks what came out with a release as it was then, whatever was changed since", () => {
  const then = [stored("0.7.0", "v0.14.0"), stored("0.7.1", null)];
  const now = [stored("0.7.0", "v0.14.0"), stored("0.7.1", null, "two")];
  expect(newlyReleased("v0.15.0", then, now)).toEqual([stored("0.7.1", "v0.15.0").fingerprint]);
});

it("marks nothing twice, and nothing of a line that was dropped", () => {
  const then = [stored("0.7.1", null)];
  expect(newlyReleased("desktop-v0.6.0", then, [stored("0.7.1", "v0.15.0")])).toEqual([]);
  expect(newlyReleased("v0.15.0", then, [stored("0.8.0", null)])).toEqual([]);
  // A file that somebody deleted comes back with its line.
  expect(newlyReleased("v0.15.0", then, [stored("0.7.2", null)])).toHaveLength(1);
});
