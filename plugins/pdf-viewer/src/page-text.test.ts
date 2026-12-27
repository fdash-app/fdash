import { describe, expect, it } from "vitest";
import { joinPieces, partsOf } from "./page-text.ts";

const PIECES = [
  { str: "The cop", hasEOL: false },
  { str: "per", hasEOL: false },
  { str: "", hasEOL: true },
  { str: "lantern hangs", hasEOL: true },
  { str: "here", hasEOL: false },
];

describe("the text of a page", () => {
  it("joins the pieces of a line, and lines with a line end", () => {
    expect(joinPieces(PIECES)).toBe("The copper\nlantern hangs\nhere");
    expect(joinPieces([])).toBe("");
  });

  it("finds the parts of the pieces a span goes over, also of several spans in one piece", () => {
    const text = joinPieces(PIECES);
    const span = (part: string) => ({ at: text.indexOf(part), length: part.length });
    expect(partsOf(PIECES, [span("copper"), span("lantern"), span("hangs\nhere")])).toEqual([
      [
        { piece: 0, from: 4, to: 7 },
        { piece: 1, from: 0, to: 3 },
      ],
      [{ piece: 3, from: 0, to: 7 }],
      [
        { piece: 3, from: 8, to: 13 },
        { piece: 4, from: 0, to: 4 },
      ],
    ]);
    expect(partsOf(PIECES, [span("T"), span("h"), span("copper\nlan")])[2]).toEqual([
      { piece: 0, from: 4, to: 7 },
      { piece: 1, from: 0, to: 3 },
      { piece: 3, from: 0, to: 3 },
    ]);
  });
});
