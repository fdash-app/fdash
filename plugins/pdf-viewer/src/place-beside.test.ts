import { describe, expect, it } from "vitest";
import { placeBeside, type SeenPiece } from "./place-beside.ts";

const piece = (left: number, right: number, top: number, bottom: number, turn = 0): SeenPiece => ({
  left,
  right,
  top,
  bottom,
  turn,
  isRtl: false,
});

/** Two pieces in the first line, one in the second. */
const BOXES = [piece(10, 50, 10, 20), piece(60, 90, 10, 20), piece(10, 40, 30, 40)];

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

  it("is on the other side of text that is read from right to left", () => {
    const hebrew = [{ ...piece(100, 200, 10, 20), isRtl: true }];
    expect(placeBeside(hebrew, 220, 15)).toEqual({ index: 0, isAfter: false });
    expect(placeBeside(hebrew, 80, 15)).toEqual({ index: 0, isAfter: true });
    expect(placeBeside(hebrew, 220, 2)).toEqual({ index: 0, isAfter: false });
  });

  it("follows the text of a turned page", () => {
    // Read down, the second line to the left of the first.
    const onItsSide = [piece(80, 90, 100, 200, 90), piece(50, 60, 100, 200, 90)];
    expect(placeBeside(onItsSide, 55, 90)).toEqual({ index: 1, isAfter: false });
    expect(placeBeside(onItsSide, 55, 210)).toEqual({ index: 1, isAfter: true });
    expect(placeBeside(onItsSide, 70, 150)).toEqual({ index: 1, isAfter: false });
    const upsideDown = [piece(100, 200, 50, 60, 180), piece(100, 200, 20, 30, 180)];
    expect(placeBeside(upsideDown, 210, 25)).toEqual({ index: 1, isAfter: false });
    expect(placeBeside(upsideDown, 90, 55)).toEqual({ index: 0, isAfter: true });
    // Read up, the second line to the right.
    const otherSide = [piece(20, 30, 100, 200, 270), piece(50, 60, 100, 200, -90)];
    expect(placeBeside(otherSide, 55, 210)).toEqual({ index: 1, isAfter: false });
    expect(placeBeside(otherSide, 25, 90)).toEqual({ index: 0, isAfter: true });
  });

  it("looks only at text that is turned as the nearest one, and at none that stands aslant", () => {
    const stamp = piece(300, 310, 0, 100, 90);
    expect(placeBeside([stamp, ...BOXES], 95, 15)).toEqual({ index: 2, isAfter: true });
    expect(placeBeside([piece(0, 100, 0, 100, 30)], 110, 50)).toBeUndefined();
  });
});
