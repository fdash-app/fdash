import { describe, expect, it } from "vitest";
import { placeBeside } from "./place-beside.ts";

/** Two pieces in the first line, one in the second. */
const BOXES = [
  { left: 10, right: 50, top: 10, bottom: 20 },
  { left: 60, right: 90, top: 10, bottom: 20 },
  { left: 10, right: 40, top: 30, bottom: 40 },
];

describe("the place in the text a point beside it means", () => {
  it("is the near end of the nearest piece in the line at that height", () => {
    expect(placeBeside(BOXES, 2, 15)).toEqual({ index: 0, isAfter: false });
    expect(placeBeside(BOXES, 200, 15)).toEqual({ index: 1, isAfter: true });
    expect(placeBeside(BOXES, 52, 15)).toEqual({ index: 0, isAfter: true });
    expect(placeBeside(BOXES, 58, 15)).toEqual({ index: 1, isAfter: false });
    expect(placeBeside(BOXES, 200, 35)).toEqual({ index: 2, isAfter: true });
  });

  it("is the beginning of the line below when there is none at that height, or the end of the text", () => {
    expect(placeBeside(BOXES, 45, 2)).toEqual({ index: 0, isAfter: false });
    expect(placeBeside(BOXES, 45, 25)).toEqual({ index: 2, isAfter: false });
    expect(placeBeside(BOXES, 45, 90)).toEqual({ index: 2, isAfter: true });
    expect(placeBeside([], 45, 90)).toBeUndefined();
  });
});
